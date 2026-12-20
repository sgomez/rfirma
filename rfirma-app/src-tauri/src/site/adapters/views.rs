//! Tipos de salida que cruzan hacia la ventana de sede y sus conversiones (ADR-0011).

use serde::Serialize;

use crate::crossing::crossing;

use crate::signing::domain::bridge::Format;
use crate::site::adapters::frontier;
use crate::site::application::errand::{LocalBatchItem, Moment, NoChannel, ServiceRefusal};
use crate::site::domain::protocol::{CounterTarget, Refusal, SignatureRound};
use crate::site::domain::site_origin::SiteOrigin;

use crate::identity::adapters::views::CertificateView;
use crate::identity::domain::certificate::ListedCertificate;

mod document_type;
mod local_batch;
mod outcome;

pub use document_type::DocumentTypeView;
pub use local_batch::LocalBatchItemView;
pub use outcome::{NoCertificateView, RefusalSituationView, SiteOutcomeView};

crossing! {
    /// Trámite de sede tal como lo recibe su ventana.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SiteErrandView {
        /// Origen de la petición.
        pub origin: Option<String>,
        /// Etapa actual del trámite.
        pub stage: SiteStageView,
    }
}

impl SiteErrandView {
    /// Una etapa sin origen que atribuir.
    fn at(stage: SiteStageView) -> Self {
        Self {
            origin: None,
            stage,
        }
    }

    /// Estado inicial a la espera de la petición de la sede.
    pub fn waiting() -> Self {
        Self::at(SiteStageView::Waiting)
    }

    /// Estado cuando el canal no ha podido abrirse.
    pub fn no_channel(reason: NoChannelView) -> Self {
        Self::at(SiteStageView::NoChannel { reason })
    }

    /// Estado cuando el navegador no llega a comunicarse con el canal en el tiempo previsto.
    pub fn unreachable() -> Self {
        Self::at(SiteStageView::Unreachable)
    }

    /// Estado de rechazo de la petición sin canal disponible.
    pub fn refused(refusal: &Refusal) -> Self {
        Self {
            origin: None,
            stage: SiteStageView::Outcome {
                outcome: SiteOutcomeView::Refused {
                    situation: refusal.situation().into(),
                    detail: format!("{}: {}", refusal.code(), refusal.detail()),
                    server: refusal.untrusted_server().map(str::to_owned),
                },
            },
        }
    }

    /// Estado de rechazo por un servicio de la sede cuyo certificado no se reconoce.
    pub fn refused_by_a_service(refused: &ServiceRefusal) -> Self {
        let (failure, code) = frontier::told(&refused.refusal());
        let situation = match refused {
            ServiceRefusal::Batch(error) => error.situation().into(),
            ServiceRefusal::Triphase(_) => RefusalSituationView::UntrustedServerCertificate,
        };
        Self::at(SiteStageView::Outcome {
            outcome: SiteOutcomeView::Refused {
                situation,
                detail: format!("{code}: {}", failure.detail),
                server: Some(refused.server().to_owned()),
            },
        })
    }

    /// Estado cuando no hay certificados disponibles para la operación.
    pub fn without_certificates(reason: NoCertificateView, owned: usize) -> Self {
        Self {
            origin: None,
            stage: SiteStageView::NoCertificate { reason, owned },
        }
    }

    /// Estado de solicitud de consentimiento para identificación.
    pub fn asking_for_consent(certificates: &[ListedCertificate], not_accepted: usize) -> Self {
        Self {
            origin: None,
            stage: SiteStageView::AskingForConsent {
                certificates: rows_of(certificates),
                narrowed: not_accepted > 0,
                not_accepted,
            },
        }
    }

    /// Estado de guardado: el nombre que se muestra, nunca la ruta (ADR-0011).
    pub fn saving(filename: Option<&str>) -> Self {
        Self {
            origin: None,
            stage: SiteStageView::Saving {
                filename: filename.map(str::to_owned),
            },
        }
    }

    /// Estado de carga.
    pub fn loading(multiple: bool) -> Self {
        Self {
            origin: None,
            stage: SiteStageView::Loading { multiple },
        }
    }

    /// Estado de solicitud de consentimiento para el lote remoto.
    pub fn asking_to_sign_the_batch(
        signs: usize,
        certificates: &[ListedCertificate],
        not_accepted: usize,
        already_chosen: Option<&str>,
        without_asking: bool,
        sha1_allowed: bool,
        sha1_to_allow: bool,
    ) -> Self {
        Self {
            origin: None,
            stage: SiteStageView::AskingToSignTheBatch {
                signs,
                certificates: rows_of(certificates),
                narrowed: not_accepted > 0,
                not_accepted,
                already_chosen: already_chosen.map(str::to_owned),
                without_asking,
                sha1_allowed,
                sha1_to_allow,
            },
        }
    }

    /// Estado de solicitud de consentimiento para el lote local, con el resumen de cada elemento.
    pub fn asking_to_sign_the_local_batch(
        items: &[LocalBatchItem],
        certificates: &[ListedCertificate],
        not_accepted: usize,
        already_chosen: Option<&str>,
        without_asking: bool,
        sha1_allowed: bool,
        sha1_to_allow: bool,
    ) -> Self {
        Self {
            origin: None,
            stage: SiteStageView::AskingToSignTheLocalBatch {
                items: items.iter().map(LocalBatchItemView::from).collect(),
                certificates: rows_of(certificates),
                narrowed: not_accepted > 0,
                not_accepted,
                already_chosen: already_chosen.map(str::to_owned),
                without_asking,
                sha1_allowed,
                sha1_to_allow,
            },
        }
    }

    /// Estado en el que la firma espera a que la persona confirme lo que el original señala.
    pub fn asking_to_confirm(message_code: &str) -> Self {
        Self {
            origin: None,
            stage: SiteStageView::AskingToConfirm {
                message_code: message_code.to_owned(),
            },
        }
    }
}

fn rows_of(certificates: &[ListedCertificate]) -> Vec<CertificateView> {
    certificates
        .iter()
        .cloned()
        .map(CertificateView::from)
        .collect()
}

impl SiteErrandView {
    /// El momento del trámite, con el origen que le atribuye la sede que lo pide.
    pub fn of(moment: &Moment, origin: &SiteOrigin) -> Self {
        Self {
            origin: origin.host().map(str::to_owned),
            ..Self::from(moment)
        }
    }
}

impl From<&Moment> for SiteErrandView {
    #[expect(clippy::too_many_lines)]
    fn from(moment: &Moment) -> Self {
        match moment {
            Moment::Waiting => Self::waiting(),
            Moment::AskingForConsent {
                certificates,
                not_accepted,
            } => Self::asking_for_consent(certificates, *not_accepted),
            Moment::AskingToSign {
                document,
                format,
                round,
                certificates,
                not_accepted,
                already_chosen,
                without_asking,
                sha1_allowed,
                sha1_to_allow,
                precalculated_hash,
                through_the_site_server,
            } => Self::at(SiteStageView::AskingToSign {
                document: document.handle.clone(),
                name: document.name.clone(),
                detected: document.detected.into(),
                sha256: document.sha256.clone(),
                signing: (*format).into(),
                round: (*round).into(),
                certificates: rows_of(certificates),
                narrowed: *not_accepted > 0,
                not_accepted: *not_accepted,
                already_chosen: already_chosen.clone(),
                without_asking: *without_asking,
                sha1_allowed: *sha1_allowed,
                sha1_to_allow: *sha1_to_allow,
                precalculated_hash: *precalculated_hash,
                through_the_site_server: *through_the_site_server,
            }),
            Moment::MarkingTheArea { document } => Self::at(SiteStageView::MarkingTheArea {
                document: document.clone(),
            }),
            Moment::AskingToConfirm { message_code } => Self::asking_to_confirm(message_code),
            Moment::AskingToSignTheBatch {
                signs,
                certificates,
                not_accepted,
                already_chosen,
                without_asking,
                sha1_allowed,
                sha1_to_allow,
            } => Self::asking_to_sign_the_batch(
                *signs,
                certificates,
                *not_accepted,
                already_chosen.as_deref(),
                *without_asking,
                *sha1_allowed,
                *sha1_to_allow,
            ),
            Moment::AskingToSignTheLocalBatch {
                items,
                certificates,
                not_accepted,
                already_chosen,
                without_asking,
                sha1_allowed,
                sha1_to_allow,
            } => Self::asking_to_sign_the_local_batch(
                items,
                certificates,
                *not_accepted,
                already_chosen.as_deref(),
                *without_asking,
                *sha1_allowed,
                *sha1_to_allow,
            ),
            Moment::NoCertificate { reason, owned } => {
                Self::without_certificates((*reason).into(), *owned)
            }
            Moment::Saving { filename } => Self::saving(filename.as_deref()),
            Moment::Loading { multiple } => Self::loading(*multiple),
            Moment::NoChannel(NoChannel::ChannelNotOpened) => {
                Self::no_channel(NoChannelView::ChannelNotOpened)
            }
            Moment::NoChannel(NoChannel::LocalCaMissing) => {
                Self::no_channel(NoChannelView::LocalCaMissing)
            }
            Moment::RefusedWithoutChannel(refusal) | Moment::ShowingTheRefusal(refusal) => {
                Self::refused(refusal)
            }
            Moment::ShowingTheServiceRefusal(refused) => Self::refused_by_a_service(refused),
            Moment::Unreachable => Self::unreachable(),
            Moment::OldWebClient => Self::at(SiteStageView::OldWebClient),
        }
    }
}

crossing! {
    /// Qué es lo que la sede pide firmar, según el formato de su petición.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum SigningKindView {
        /// Un documento PDF.
        Pdf,
        /// Un binario que no es un PDF.
        Challenge,
        /// Un documento XML.
        Xml,
        /// Una factura electrónica.
        Invoice,
    }
}

impl From<Format> for SigningKindView {
    fn from(format: Format) -> Self {
        match format {
            Format::Pades => Self::Pdf,
            Format::Cades | Format::CadesAsicS | Format::Cms | Format::Pkcs1 => Self::Challenge,
            Format::Xades(_) => Self::Xml,
            Format::FacturaE => Self::Invoice,
        }
    }
}

crossing! {
    /// Tipo de operación de firma solicitada por la sede.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(tag = "kind", rename_all = "camelCase")]
    pub enum SignatureRoundView {
        /// Firma inicial de un documento.
        Sign,
        /// Cofirma de un documento previamente firmado.
        Cosign,
        /// Contrafirma de las firmas que ya trae el documento.
        Counter {
            /// A cuáles de ellas alcanza.
            target: CounterTargetView,
        },
    }
}

impl From<SignatureRound> for SignatureRoundView {
    fn from(round: SignatureRound) -> Self {
        match round {
            SignatureRound::First => Self::Sign,
            SignatureRound::Again => Self::Cosign,
            SignatureRound::Counter { target } => Self::Counter {
                target: target.into(),
            },
        }
    }
}

crossing! {
    /// A cuáles de las firmas que trae el documento alcanza una contrafirma.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum CounterTargetView {
        /// Se contrafirma el árbol entero.
        Tree,
        /// Se contrafirman solo las hojas.
        Leafs,
    }
}

impl From<CounterTarget> for CounterTargetView {
    fn from(target: CounterTarget) -> Self {
        match target {
            CounterTarget::Tree => Self::Tree,
            CounterTarget::Leafs => Self::Leafs,
        }
    }
}

crossing! {
    /// Etapa del trámite mostrada en la ventana de sede.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(tag = "kind", rename_all = "camelCase")]
    pub enum SiteStageView {
        /// En espera de la petición de la sede.
        Waiting,
        /// Solicitud de consentimiento de identificación.
        #[serde(rename_all = "camelCase")]
        AskingForConsent {
            /// Certificados disponibles para la selección.
            certificates: Vec<CertificateView>,
            /// Si la sede acotó la lista: hay certificados de la persona que no acepta.
            narrowed: bool,
            /// Cuántos certificados de la persona no acepta la sede.
            not_accepted: usize,
        },
        /// La persona marca sobre el PDF el área de la firma visible.
        MarkingTheArea {
            /// Asa del documento que manda la sede.
            document: String,
        },
        /// Solicitud de consentimiento de firma.
        #[serde(rename_all = "camelCase")]
        AskingToSign {
            /// Asa del documento que manda la sede.
            document: String,
            /// El nombre que propone la sede para el documento, si lo propone.
            name: Option<String>,
            /// El tipo que rFirma detecta en los bytes del documento (ADR-0050).
            detected: DocumentTypeView,
            /// El SHA-256 del documento, en hexadecimal.
            sha256: String,
            /// Qué es lo que se va a firmar.
            signing: SigningKindView,
            /// Tipo de firma solicitada.
            round: SignatureRoundView,
            /// Certificados disponibles para la selección.
            certificates: Vec<CertificateView>,
            /// Si la sede acotó la lista: hay certificados de la persona que no acepta.
            narrowed: bool,
            /// Cuántos certificados de la persona no acepta la sede.
            not_accepted: usize,
            /// Asa del certificado que ya está resuelto, si lo está.
            already_chosen: Option<String>,
            /// Si la ventana consiente sola con `already_chosen`, sin esperar a la persona.
            without_asking: bool,
            /// Si se firma con SHA-1 porque la persona lo permite, para recordárselo.
            sha1_allowed: bool,
            /// Si la firma pide SHA-1 y la persona no lo permite todavía: la ventana se lo pregunta.
            sha1_to_allow: bool,
            /// Si lo que se recibe es una huella precalculada y no el documento.
            precalculated_hash: bool,
            /// Si el servidor trifásico de la sede prepara la firma.
            through_the_site_server: bool,
        },
        /// La firma espera a que la persona confirme lo que el validador del original señala.
        #[serde(rename_all = "camelCase")]
        AskingToConfirm {
            /// Código del mensaje con el que pregunta el original.
            message_code: String,
        },
        /// Solicitud de consentimiento del lote remoto.
        #[serde(rename_all = "camelCase")]
        AskingToSignTheBatch {
            /// Cuántas firmas lleva el lote.
            signs: usize,
            /// Certificados disponibles para la selección.
            certificates: Vec<CertificateView>,
            /// Si la sede acotó la lista: hay certificados de la persona que no acepta.
            narrowed: bool,
            /// Cuántos certificados de la persona no acepta la sede.
            not_accepted: usize,
            /// Asa del certificado preseleccionado: el fijado en la sesión o el único candidato.
            already_chosen: Option<String>,
            /// Si la ventana consiente sola con `already_chosen`, sin esperar a la persona.
            without_asking: bool,
            /// Si el lote se firma con SHA-1 porque la persona lo permite, para recordárselo.
            sha1_allowed: bool,
            /// Si el lote pide SHA-1 y la persona no lo permite todavía: la ventana se lo pregunta.
            sha1_to_allow: bool,
        },
        /// Solicitud de consentimiento del lote local, con el resumen de cada elemento.
        #[serde(rename_all = "camelCase")]
        AskingToSignTheLocalBatch {
            /// Los elementos del lote, en el orden en que la sede los declaró.
            items: Vec<LocalBatchItemView>,
            /// Certificados disponibles para la selección.
            certificates: Vec<CertificateView>,
            /// Si la sede acotó la lista: hay certificados de la persona que no acepta.
            narrowed: bool,
            /// Cuántos certificados de la persona no acepta la sede.
            not_accepted: usize,
            /// Asa del certificado preseleccionado: el fijado en la sesión o el único candidato.
            already_chosen: Option<String>,
            /// Si la ventana consiente sola con `already_chosen`, sin esperar a la persona.
            without_asking: bool,
            /// Si el lote se firma con SHA-1 porque la persona lo permite, para recordárselo.
            sha1_allowed: bool,
            /// Si el lote pide SHA-1 y la persona no lo permite todavía: la ventana se lo pregunta.
            sha1_to_allow: bool,
        },
        /// Canal no disponible.
        NoChannel {
            /// Causa de la indisponibilidad.
            reason: NoChannelView,
        },
        /// Resultado final del trámite.
        Outcome {
            /// Desenlace del trámite.
            outcome: SiteOutcomeView,
        },
        /// Sin certificados aplicables.
        #[serde(rename_all = "camelCase")]
        NoCertificate {
            /// Causa de la ausencia de certificados.
            reason: NoCertificateView,
            /// Número de certificados en el almacén.
            owned: usize,
        },
        /// Guardando un fichero: el nombre que se muestra, nunca la ruta.
        Saving {
            /// Nombre de fichero propuesto por la sede, si lo hay.
            filename: Option<String>,
        },
        /// Cargando uno o varios ficheros.
        Loading {
            /// Si la sede pide varios ficheros o uno solo.
            multiple: bool,
        },
        /// Canal abierto pero el navegador nunca conectó o envió mensaje inicial.
        Unreachable,
        /// La página usa un cliente web anterior al mínimo; el canal se abre al descartarlo.
        OldWebClient,
    }
}

crossing! {
    /// Causa por la que no hay canal de comunicación con la sede.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum NoChannelView {
        /// No se pudo abrir el puerto local.
        ChannelNotOpened,
        /// La entidad emisora local no está instalada.
        LocalCaMissing,
    }
}

#[cfg(test)]
mod tests;
