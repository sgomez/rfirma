//! Respuestas finales del trámite para la sede y la ventana: cada caso de uso que contesta devuelve su `SiteOutcome` y cierra el trámite vivo (ADR-0009).

use std::path::Path;

use crate::identity::domain::certificate::TokenCertificate;
use crate::site::domain::protocol::SiteFilter;
use crate::site::domain::signing::SiteSignature;

use super::outcome::{ErrandStep, NoCertificate, ServiceRefusal, SiteOutcome};
use super::state::{LiveErrand, Operation};
use super::Choice;
use super::ConsentError;
use crate::site::application::filtering;
use crate::site::application::session::SiteRefusal;
use crate::site::ports::{FilterEngine, Neighbours, Scratch};

/// Caso de uso: la persona consiente identificarse y entrega el certificado.
pub fn identify_with<E: FilterEngine>(
    engine: &E,
    certificates: &dyn Neighbours,
    filter: &SiteFilter,
    sticky: bool,
    choice: Choice<'_>,
    live: &LiveErrand,
) -> SiteOutcome {
    let found = match certificates.listed() {
        Ok(found) => found,
        Err(error) => return over(live, SiteOutcome::Refused(SiteRefusal::Token(error))),
    };

    identity_handed_over(engine, filter, sticky, &found, choice, certificates, live)
}

/// Caso de uso: la persona entrega un certificado concreto tras comprobar el filtro.
pub fn identity_handed_over<E: FilterEngine>(
    engine: &E,
    filter: &SiteFilter,
    sticky: bool,
    found: &[TokenCertificate],
    choice: Choice<'_>,
    certificates: &dyn Neighbours,
    live: &LiveErrand,
) -> SiteOutcome {
    let chosen = match filtering::usable_certificate_for_the_site(
        engine,
        filter,
        found,
        choice.certificate,
        certificates,
    ) {
        Ok(chosen) => chosen,
        Err(error) => {
            return over(
                live,
                SiteOutcome::Refused(SiteRefusal::NotUsableForTheSite(error)),
            )
        }
    };

    choice.save_the_box(filter, found, chosen, certificates);
    if sticky {
        live.stick(chosen.reference());
    }

    over(live, SiteOutcome::Certificate(chosen.der().to_vec()))
}

/// Caso de uso: la persona entrega la firma completada.
pub fn signature_handed_over(live: &LiveErrand, signed: &SiteSignature) -> SiteOutcome {
    over(
        live,
        SiteOutcome::Signature {
            signer_der: signed.signer_der.clone(),
            signature: signed.signature.clone(),
            chosen_document: live.the_chosen_document(),
        },
    )
}

/// Caso de uso: la persona entrega el resultado del lote remoto tal cual llegó del postsigner.
pub fn batch_handed_over(
    live: &LiveErrand,
    result: Vec<u8>,
    signer_der: Option<Vec<u8>>,
) -> SiteOutcome {
    over(live, SiteOutcome::Batch { result, signer_der })
}

/// Caso de uso: la firma falla y se notifica el rechazo correspondiente a la sede.
pub fn the_signature_did_not_come_out(live: &LiveErrand, refusal: SiteRefusal) -> SiteOutcome {
    over(live, SiteOutcome::Refused(refusal))
}

/// Caso de uso: la persona cancela el trámite.
pub fn declined(live: &LiveErrand) -> SiteOutcome {
    over(live, SiteOutcome::Cancelled)
}

/// Caso de uso: se escribe en la ruta que la persona eligió; si no se puede, el trámite sigue esperando otro destino (`JSEUIManager`, 1.9.2).
pub fn saved(
    scratch: &dyn Scratch,
    path: &Path,
    data: &[u8],
    signer_der: Option<&[u8]>,
    live: &LiveErrand,
) -> Result<SiteOutcome, String> {
    scratch.write(path, data)?;
    Ok(over(
        live,
        match signer_der {
            Some(signer_der) => SiteOutcome::Signature {
                signer_der: signer_der.to_vec(),
                signature: data.to_vec(),
                chosen_document: live.the_chosen_document(),
            },
            None => SiteOutcome::Saved,
        },
    ))
}

/// Caso de uso: se leen los ficheros que la persona eligió y se entregan a la sede.
pub fn loaded(
    scratch: &dyn Scratch,
    chosen: &[(String, std::path::PathBuf)],
    live: &LiveErrand,
) -> SiteOutcome {
    let mut files = Vec::with_capacity(chosen.len());
    for (name, path) in chosen {
        match scratch.read(path) {
            Ok(bytes) => files.push((name.clone(), bytes)),
            Err(detail) => {
                return over(
                    live,
                    SiteOutcome::Refused(SiteRefusal::CannotLoadData(detail)),
                )
            }
        }
    }
    over(live, SiteOutcome::Loaded(files))
}

/// Paso cuando la persona no tiene ningún certificado instalado.
pub(super) fn no_certificate_at_all() -> ErrandStep {
    ErrandStep::NoCertificate {
        reason: NoCertificate::NotOne,
        owned: 0,
        answered: None,
    }
}

/// Paso cuando la sede excluye todos los certificados instalados.
///
/// Con ventana delante la negativa espera a que la persona cierre: instalar
/// otro certificado todavía puede arreglarlo. En `headless` no hay ventana que
/// cerrar, así que la sede recibe su código en el acto, como siempre.
pub(super) fn no_certificate_the_site_accepts(
    live: &LiveErrand,
    owned: usize,
    headless: bool,
) -> ErrandStep {
    let answered = headless.then(|| {
        over(
            live,
            SiteOutcome::Refused(SiteRefusal::NoCertificateTheSiteAccepts),
        )
    });
    ErrandStep::NoCertificate {
        reason: NoCertificate::TheSiteExcludedThemAll,
        owned,
        answered,
    }
}

/// Contesta a la sede y cierra el trámite.
pub(super) fn answering(live: &LiveErrand, reply: SiteOutcome) -> ErrandStep {
    ErrandStep::Answering(over(live, reply))
}

/// Envía el desenlace a la sede y finaliza el trámite activo.
pub(super) fn over(live: &LiveErrand, reply: SiteOutcome) -> SiteOutcome {
    live.answer_the_site(&reply);
    live.end();
    reply
}

/// Enseña el rechazo si es de los que se enseñan antes de contestar; si no, lo contesta en el acto. El de una operación ya contestada se calla.
pub(super) fn shown_or_told_to_the_site(
    live: &LiveErrand,
    operation: Operation,
    refusal: SiteRefusal,
) -> ConsentError {
    if !live.still_attends(operation) {
        return ConsentError::Declined;
    }
    match ServiceRefusal::shown_of(refusal) {
        Ok(shown) => {
            let refusal = shown.refusal();
            live.show_the_service_refusal(shown);
            ConsentError::Shown(refusal)
        }
        Err(refusal) => ConsentError::Refused(super::told_to_the_site(live, refusal)),
    }
}
