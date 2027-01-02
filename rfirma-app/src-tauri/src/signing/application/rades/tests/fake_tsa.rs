//! Una TSA de mentira tras el puerto: sella de verdad lo que le llega, lo rechaza, calla o contesta otra cosa, y apunta qué se le pidió.

use std::sync::{Arc, Mutex};

use openssl::hash::MessageDigest;
use openssl::sign::Signer;

use super::cosign::{header_and_length, tlv};
use super::{an_rsa_key, issued, Holder};
use crate::signing::domain::tsa::Tsa;
use crate::signing::ports::TimestampAuthority;

const SEQUENCE: u8 = 0x30;
const SET: u8 = 0x31;
const OCTETS: u8 = 0x04;
const EXPLICIT_0: u8 = 0xa0;
const SHA256: &[u8] = b"\x06\x09\x60\x86\x48\x01\x65\x03\x04\x02\x01";
const RSA_ENCRYPTION: &[u8] = b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x01\x01\x05\x00";
const SIGNED_DATA: &[u8] = b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x07\x02";
const TST_INFO: &[u8] = b"\x06\x0b\x2a\x86\x48\x86\xf7\x0d\x01\x09\x10\x01\x04";
const CONTENT_TYPE: &[u8] = b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x09\x03";
const MESSAGE_DIGEST: &[u8] = b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x09\x04";
const SIGNING_CERTIFICATE_V2: &[u8] = b"\x06\x0b\x2a\x86\x48\x86\xf7\x0d\x01\x09\x10\x02\x2f";
const ONE: &[u8] = b"\x02\x01\x01";
const REJECTION: &[u8] = b"\x30\x05\x30\x03\x02\x01\x02";

/// Qué hace la TSA con lo que le llega.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Conduct {
    Stamps,
    Refuses,
    DoesNotAnswer,
    AnswersAWebPage,
    StampsAnotherSignature,
}

/// Lo que le llegó en una llamada; `imprint` es el `MessageImprint` en DER.
pub(crate) struct Heard {
    pub(crate) url: String,
    pub(crate) login: Option<(String, String)>,
    pub(crate) policy: Vec<u8>,
    pub(crate) imprint: Vec<u8>,
}

pub(crate) struct FakeTsa {
    conduct: Conduct,
    holder: Holder,
    heard: Mutex<Vec<Heard>>,
}

impl FakeTsa {
    pub(crate) fn that(conduct: Conduct) -> Arc<Self> {
        Arc::new(Self {
            conduct,
            holder: issued("TSA DE PRUEBAS", 7, an_rsa_key(), None),
            heard: Mutex::default(),
        })
    }

    /// Las llamadas que le han llegado, en orden.
    pub(crate) fn heard(&self) -> std::sync::MutexGuard<'_, Vec<Heard>> {
        crate::lock(&self.heard)
    }

    fn token(&self, policy: &[u8], imprint: &[u8], nonce: &[u8]) -> Vec<u8> {
        let info = tlv(
            SEQUENCE,
            &[
                ONE,
                policy,
                imprint,
                ONE,
                &tlv(0x18, b"20231114221320Z"),
                nonce,
            ]
            .concat(),
        );
        let certificate = self.holder.der();
        let sha256 = tlv(SEQUENCE, SHA256);
        let attributes = [
            attribute(CONTENT_TYPE, TST_INFO),
            attribute(MESSAGE_DIGEST, &tlv(OCTETS, &openssl::sha::sha256(&info))),
            attribute(
                SIGNING_CERTIFICATE_V2,
                &nested(3, &tlv(OCTETS, &openssl::sha::sha256(&certificate))),
            ),
        ]
        .concat();
        let name = self.holder.certificate.issuer_name().to_der();
        let signer = [
            ONE,
            &tlv(
                SEQUENCE,
                &[&name.expect("el emisor en DER")[..], b"\x02\x01\x07"].concat(),
            ),
            &sha256,
            &tlv(EXPLICIT_0, &attributes),
            &tlv(SEQUENCE, RSA_ENCRYPTION),
            &tlv(OCTETS, &self.signs(&tlv(SET, &attributes))),
        ]
        .concat();
        let content = [TST_INFO, &tlv(EXPLICIT_0, &tlv(OCTETS, &info))].concat();
        let signed_data = [
            b"\x02\x01\x03",
            &tlv(SET, &sha256)[..],
            &tlv(SEQUENCE, &content),
            &tlv(EXPLICIT_0, &certificate),
            &tlv(SET, &tlv(SEQUENCE, &signer)),
        ]
        .concat();
        let wrapped = tlv(EXPLICIT_0, &tlv(SEQUENCE, &signed_data));
        tlv(SEQUENCE, &[SIGNED_DATA, &wrapped].concat())
    }

    fn signs(&self, data: &[u8]) -> Vec<u8> {
        let mut signer = Signer::new(MessageDigest::sha256(), &self.holder.key).expect("firmador");
        signer.update(data).expect("datos");
        signer.sign_to_vec().expect("firma")
    }
}

impl TimestampAuthority for FakeTsa {
    fn answer(&self, tsa: &Tsa, request: &[u8]) -> Result<Vec<u8>, String> {
        let [_version, imprint, policy, nonce, _certificate] = &children(request)[..] else {
            panic!("la petición lleva versión, huella, política, nonce y certificado");
        };
        self.heard().push(Heard {
            url: tsa.url().to_string(),
            login: tsa
                .login()
                .map(|(user, password)| (user.to_owned(), password.to_owned())),
            policy: policy.clone(),
            imprint: imprint.clone(),
        });
        let granted = |imprint: &[u8]| {
            let status = b"\x30\x03\x02\x01\x00";
            let token = self.token(policy, imprint, nonce);
            tlv(SEQUENCE, &[&status[..], &token].concat())
        };
        match self.conduct {
            Conduct::Stamps => Ok(granted(imprint)),
            Conduct::Refuses => Ok(REJECTION.to_vec()),
            Conduct::DoesNotAnswer => Err("no contesta".to_owned()),
            Conduct::AnswersAWebPage => Ok(b"<html>Inicie sesion</html>".to_vec()),
            Conduct::StampsAnotherSignature => {
                let mut another = imprint.clone();
                *another.last_mut().expect("la huella no está vacía") ^= 1;
                Ok(granted(&another))
            }
        }
    }
}

fn attribute(oid: &[u8], value: &[u8]) -> Vec<u8> {
    tlv(SEQUENCE, &[oid, &tlv(SET, value)].concat())
}

fn nested(depth: usize, value: &[u8]) -> Vec<u8> {
    (0..depth).fold(value.to_vec(), |inner, _| tlv(SEQUENCE, &inner))
}

/// Los hijos de un elemento DER, cada uno entero.
pub(crate) fn children(der: &[u8]) -> Vec<Vec<u8>> {
    let mut rest = &der[header_and_length(der).0..];
    let mut children = Vec::new();
    while !rest.is_empty() {
        let (header, length) = header_and_length(rest);
        let (child, after) = rest.split_at(header + length);
        children.push(child.to_vec());
        rest = after;
    }
    children
}
