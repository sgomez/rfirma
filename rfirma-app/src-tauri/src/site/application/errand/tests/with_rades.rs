//! Pruebas de las peticiones de sede que firma rades, de la URL al cable y con el puente sin abrir.

use super::support::*;
use super::support_requests::*;
use crate::documents::application::documents::OpenedDocuments;
use crate::identity::application::tests::{a_usable_certificate, listed_from};
use crate::signing::application::session;
use crate::signing::application::tests::{a_memory, A_CADES_SIGNATURE};
use crate::site::application::errand::*;
use crate::site::domain::channel::ArrivalMode;
use crate::site::domain::protocol::{AfirmaUrl, ChannelMessage, NegotiatedCredential};
use base64::Engine as _;
use rades::cades::{decode, Signer};

const A_DOCUMENT: &[u8] = b"\x00\x01un documento de la sede";

/// Lo que rFirma consume antes de firmar y el puente pasa por alto.
const CONSUMED_BEFORE_SIGNING: &str = "filter=issuer.contains:PRUEBAS\n\
    filters=issuer.contains:PRUEBAS\n\
    filters.1=issuer.contains:PRUEBAS\n\
    filters.2=nonexpired:\n\
    filenameExts=bin\n\
    filenameDescription=Datos\n\
    filenameCurrentDir=/home/persona\n\
    filenameSaveExts=p7s\n\
    filenameSaveDescription=Firmas\n\
    filenameSaveCurrentDir=/home/persona\n";

fn a_request(operation: &str, format: &str, document: &[u8], properties: &str) -> AfirmaUrl {
    let encode = base64::engine::general_purpose::URL_SAFE;
    an_operation_reading(&format!(
        "afirma://request?{operation}&idsession={CREDENTIAL}&format={format}&\
         algorithm=SHA256withRSA&dat={}&properties={}",
        encode.encode(document),
        encode.encode(properties)
    ))
}

fn an_operation_reading(text: &str) -> AfirmaUrl {
    let ChannelMessage::Operation { url } = ChannelMessage::read(text) else {
        panic!("una URL del protocolo es una operacion");
    };
    url
}

/// La firma que recibe la sede, o el motivo del rechazo, que llega sin haber pedido el PIN.
fn answered(url: AfirmaUrl, expanded: &str) -> Result<Vec<u8>, String> {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering(expanded);
    let scratch = home.path().join("errand");
    let mut neighbours = a_neighbourhood(home.path(), &listed, &opened, &memory);
    neighbours.ours = ours.clone();
    neighbours.signer = ATokenThatSigns::answering_in_ecdsa_der();
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);
    assert!(live.begin(Errand::of(
        NegotiatedCredential::Required(a_credential()),
        ArrivalMode::Awaited,
        a_codec()
    )));
    let (handle, mut wire) = the_wire();

    let step = attend(&desk, url, handle, &live).expect("hay codec negociado");
    let ErrandStep::AskingToSign(asking) = step else {
        panic!("la firma llega al consentimiento: {step:?}");
    };
    if let Err(refused) = consent(&desk, Choice::of(&asking.certificates[0].id), &live) {
        assert_eq!(neighbours.signer.attempts(), 0, "el token no firma");
        return Err(format!("{refused:?}"));
    }
    session::sign_on_token(&neighbours.signer, &neighbours.session, &the_typed_secret())
        .expect("el token firma");
    finish(&desk, &live).expect("la postfirma sale");

    let answer = what_the_site_received(&mut wire).expect("la sede recibe la firma");
    let signature = answer.split('|').nth(1).expect("certificado y firma");
    Ok(base64::engine::general_purpose::URL_SAFE
        .decode(signature)
        .expect("la firma viaja en Base64"))
}

fn asked(
    operation: &str,
    format: &str,
    document: &[u8],
    properties: &str,
) -> Result<Vec<u8>, String> {
    answered(
        a_request(operation, format, document, properties),
        properties,
    )
}

fn countersignatures_under(signers: &[Signer]) -> usize {
    signers
        .iter()
        .map(|signer| {
            signer.countersignatures().len() + countersignatures_under(signer.countersignatures())
        })
        .sum()
}

#[test]
fn an_unknown_target_is_refused_before_the_token_with_its_value() {
    for operation in ["op=countersign", "op=signandsave&cop=countersign"] {
        for format in ["CAdES", "CMS/PKCS#7"] {
            let refused = asked(operation, format, A_CADES_SIGNATURE, "target=signers\n")
                .expect_err("rades no contrafirma lo que no se pidió");

            assert!(
                refused.contains("target=signers"),
                "{operation} {format}: {refused}"
            );
        }
    }
}

#[test]
fn a_countersignature_covers_the_leafs_or_the_whole_tree_as_the_site_asks() {
    let once = asked("op=countersign", "CAdES", A_CADES_SIGNATURE, "")
        .expect("sin target se contrafirman las hojas");
    assert_eq!(
        countersignatures_under(decode(&once).expect("es un CAdES").signers()),
        1
    );

    for (declared, expected) in [
        ("", 2),
        ("target=leafs\n", 2),
        ("target=tree\n", 3),
        ("target=TREE\n", 3),
    ] {
        let twice = asked("op=countersign", "CAdES", &once, declared).expect("se contrafirma");

        assert_eq!(
            countersignatures_under(decode(&twice).expect("es un CAdES").signers()),
            expected,
            "{declared:?}"
        );
    }
}

/// Lo que recibe la sede por un lote local de una contrafirma con esos `extraparams`.
fn a_batch_countersigning(extra_params: &str) -> String {
    a_batch_answered(&format!(
        "{{\"algorithm\":\"SHA256\",\"format\":\"CAdES\",\"suboperation\":\"countersign\",\
         \"extraparams\":\"{}\",\"singlesigns\":[{{\"id\":\"001\",\"datareference\":\"{}\"}}]}}",
        in_the_batch(extra_params.as_bytes()),
        in_the_batch(A_CADES_SIGNATURE)
    ))
}

/// Lo que recibe la sede por un lote local `auto` de un PDF, un binario y una cofirma que heredan esos `extraparams`.
fn a_mixed_batch_inheriting(extra_params: &str) -> String {
    a_batch_answered(&format!(
        "{{\"algorithm\":\"SHA256\",\"format\":\"auto\",\"extraparams\":\"{}\",\"singlesigns\":[\
         {{\"id\":\"001\",\"datareference\":\"{}\"}},\
         {{\"id\":\"002\",\"datareference\":\"{}\"}},\
         {{\"id\":\"003\",\"datareference\":\"{}\",\"suboperation\":\"cosign\"}}]}}",
        in_the_batch(extra_params.as_bytes()),
        in_the_batch(A_PDF),
        in_the_batch(A_DOCUMENT),
        in_the_batch(A_CADES_SIGNATURE)
    ))
}

/// Lo que recibe la sede por ese lote local, consentido y firmado.
fn a_batch_answered(batch: &str) -> String {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);
    let engine = AnEngine::answering(&[&[0], &[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let mut neighbours = a_neighbourhood(home.path(), &listed, &opened, &memory);
    neighbours.ours = ours.clone();
    neighbours.signer = ATokenThatSigns::answering_in_ecdsa_der();
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);
    let url = an_operation_reading(&format!(
        "afirma://batch?op=batch&idsession={CREDENTIAL}&jsonbatch=true&localBatchProcess=true&dat={}",
        base64::engine::general_purpose::URL_SAFE.encode(batch)
    ));

    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSignTheLocalBatch(asked) = remembered(&live, step) else {
        panic!("un lote local pide consentimiento");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado sirve");
    finish_the_local_batch(&desk, &the_typed_secret(), &live).expect("el lote local contesta");
    the_batch_result(&mut wire)
}

#[test]
fn an_unknown_target_in_a_local_batch_fails_its_item_with_its_value() {
    let result = a_batch_countersigning("target=signers");

    assert!(result.contains("\"result\":\"ERROR_PRE\""), "{result}");
    assert!(result.contains("target=signers"), "{result}");
}

#[test]
fn a_local_batch_countersigns_the_targets_and_filters_it_declares() {
    for declared in ["", "target=tree", "filters=issuer.contains:PRUEBAS"] {
        let result = a_batch_countersigning(declared);

        assert!(
            result.contains("\"result\":\"DONE_AND_SAVED\""),
            "{declared:?}: {result}"
        );
    }
}

#[test]
fn a_mixed_local_batch_signs_its_cades_items_despite_what_only_its_pdf_reads() {
    for declared in [
        "",
        "signaturePage=1\n\
         signaturePages=1\n\
         signaturePositionOnPageLowerLeftX=10\n\
         signaturePositionOnPageLowerLeftY=10\n\
         signaturePositionOnPageUpperRightX=100\n\
         signaturePositionOnPageUpperRightY=100\n\
         visibleSignature=want\n\
         signatureRubricImage=cnVicmljYQ==\n",
        "checkSignatures=true\n",
        "allowCosigningUnregisteredSignatures=true\n",
    ] {
        let result = a_mixed_batch_inheriting(declared);

        assert_eq!(
            result.matches("\"result\":\"DONE_AND_SAVED\"").count(),
            2,
            "{declared:?}: {result}"
        );
        assert_eq!(
            result.matches("no hay libreria en grada A").count(),
            1,
            "el PDF cruza al puente"
        );
    }
}

#[test]
fn what_rfirma_consumes_before_signing_does_not_stop_a_signature() {
    for (operation, format, document) in [
        ("op=sign", "CAdES", A_DOCUMENT),
        ("op=sign", "CMS/PKCS#7", A_DOCUMENT),
        ("op=sign", "CAdES-ASiC-S", A_DOCUMENT),
        ("op=cosign", "CAdES", A_CADES_SIGNATURE),
        ("op=cosign", "CMS/PKCS#7", A_CADES_SIGNATURE),
        ("op=countersign", "CAdES", A_CADES_SIGNATURE),
        ("op=countersign", "CMS/PKCS#7", A_CADES_SIGNATURE),
    ] {
        asked(operation, format, document, CONSUMED_BEFORE_SIGNING)
            .unwrap_or_else(|refused| panic!("{operation} {format}: {refused}"));
    }
}

#[test]
fn a_signature_reaches_the_wire_with_its_mode_and_its_policy_and_without_the_box() {
    let expanded = "mode=implicit\n\
        policyIdentifier=urn:oid:1.2.3.4.5\n\
        policyIdentifierHash=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8\\=\n\
        policyIdentifierHashAlgorithm=SHA-256\n\
        signaturePage=1\n\
        visibleSignature=want\n\
        signatureRubricImage=cnVicmljYQ==\n";

    for format in ["CAdES", "auto"] {
        let signature = answered(a_request("op=sign", format, A_DOCUMENT, ""), expanded)
            .expect("sale un CAdES");

        let signed = decode(&signature).expect("es un CAdES");
        assert_eq!(signed.content(), Some(A_DOCUMENT), "{format}");
        assert!(signed.signers()[0].signature_policy().is_some(), "{format}");
    }
}
