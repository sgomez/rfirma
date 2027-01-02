//! El sello de tiempo que pide `tsaURL`: se pide a la TSA con la firma ya completa, y si no llega no hay firma (ADR-0030).

use std::collections::BTreeMap;
use std::convert::Infallible;

use ::rades::asic::{Container, Target};
use ::rades::cades::{self, SignerPath};
use ::rades::rand_core::{TryCryptoRng, TryRng};
use ::rades::time_stamp::{TimeStampRequest, TimeStampToken};
use ::rades::{DigestAlgorithm, ObjectIdentifier};

use super::admission::{
    TSA_DIGEST, TSA_PASSWORD, TSA_POLICY, TSA_REQUIRES_CERTIFICATE, TSA_URL, TSA_USER,
};
use super::algorithm::stamp_digest_algorithm;
use super::options::filled;
use super::rades_failed;
use crate::signing::domain::bridge::BridgeError;
use crate::signing::domain::tsa::Tsa;
use crate::signing::ports::TimestampAuthority;

/// Las de AutoFirma cuando la sede no las da.
const DEFAULT_POLICY: &str = "0.4.0.2023.1.1";
const DEFAULT_DIGEST: DigestAlgorithm = DigestAlgorithm::Sha512;

/// El sello pedido, con quien llama a la TSA.
pub(super) struct Stamp<'a> {
    tsa: Tsa,
    policy: ObjectIdentifier,
    digest: DigestAlgorithm,
    authority: &'a dyn TimestampAuthority,
}

impl<'a> Stamp<'a> {
    /// El que piden las claves ya admitidas, o ninguno; lo que no se puede usar falla con su clave.
    pub(super) fn requested_in(
        parameters: &BTreeMap<String, String>,
        authority: Option<&'a dyn TimestampAuthority>,
    ) -> Result<Option<Self>, BridgeError> {
        let Some(url) = parameters.get(TSA_URL) else {
            return Ok(None);
        };
        let tsa = Tsa::at(url, login_in(parameters)?).ok_or_else(|| {
            BridgeError::NotSupported(format!(
                "{TSA_URL}: no es una dirección http o https que se pueda usar"
            ))
        })?;
        if let Some(value) = parameters
            .get(TSA_REQUIRES_CERTIFICATE)
            .filter(|value| value.eq_ignore_ascii_case("false"))
        {
            return Err(BridgeError::NotSupported(format!(
                "{TSA_REQUIRES_CERTIFICATE}={value}"
            )));
        }
        let policy = parameters
            .get(TSA_POLICY)
            .map_or(DEFAULT_POLICY, String::as_str);
        let policy = ObjectIdentifier::new(policy)
            .map_err(|_| BridgeError::NotSupported(format!("{TSA_POLICY}={policy}")))?;
        let digest = parameters
            .get(TSA_DIGEST)
            .map_or(Ok(DEFAULT_DIGEST), |name| stamp_digest_algorithm(name))?;
        let authority = authority
            .ok_or_else(|| BridgeError::Failed("no hay con qué llamar a la TSA".to_owned()))?;
        Ok(Some(Self {
            tsa,
            policy,
            digest,
            authority,
        }))
    }

    pub(super) fn on_a_cms(&self, signature: &[u8]) -> Result<Vec<u8>, BridgeError> {
        let signer = SignerPath::signer(0);
        let request = cades::signature_time_stamp_request(
            signature,
            &signer,
            self.digest,
            Some(self.policy),
            &mut SystemRandom,
        )
        .map_err(rades_failed)?;
        cades::add_signature_time_stamp(signature, &signer, &self.token_for(&request)?)
            .map_err(rades_failed)
    }

    pub(super) fn on_an_asic_s(
        &self,
        container: &[u8],
        signature: &Target,
    ) -> Result<Vec<u8>, BridgeError> {
        let container = Container::open(container).map_err(rades_failed)?;
        let files = container.signature_files();
        let [file] = &files[..] else {
            return Err(BridgeError::Failed(
                "el ASiC-S no lleva una sola firma".to_owned(),
            ));
        };
        let request = container
            .signature_time_stamp_request(
                file.name(),
                signature,
                self.digest,
                Some(self.policy),
                &mut SystemRandom,
            )
            .map_err(rades_failed)?;
        container
            .add_signature_time_stamp(file.name(), signature, &self.token_for(&request)?)
            .map_err(rades_failed)
    }

    fn token_for(&self, request: &TimeStampRequest) -> Result<TimeStampToken, BridgeError> {
        let unstamped = |detail: String| {
            BridgeError::Failed(format!(
                "la TSA {} no ha dado el sello de tiempo, y la firma no sale sin él: {detail}",
                self.tsa
            ))
        };
        let response = self
            .authority
            .answer(&self.tsa, request.as_bytes())
            .map_err(unstamped)?;
        request
            .check(&response)
            .map_err(|error| unstamped(error.to_string()))
    }
}

fn login_in(parameters: &BTreeMap<String, String>) -> Result<Option<(&str, &str)>, BridgeError> {
    match (
        filled(parameters, TSA_USER),
        filled(parameters, TSA_PASSWORD),
    ) {
        (Some(user), password) => Ok(Some((user, password.unwrap_or_default()))),
        (None, Some(_)) => Err(BridgeError::NotSupported(format!(
            "{TSA_PASSWORD} sin {TSA_USER}"
        ))),
        (None, None) => Ok(None),
    }
}

/// La aleatoriedad del sistema, para el número de un solo uso de la petición.
struct SystemRandom;

impl TryRng for SystemRandom {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        let mut bytes = [0; 4];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u32::from_ne_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        let mut bytes = [0; 8];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u64::from_ne_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), Infallible> {
        getrandom::fill(bytes).expect("el generador de aleatoriedad del sistema no falla");
        Ok(())
    }
}

impl TryCryptoRng for SystemRandom {}
