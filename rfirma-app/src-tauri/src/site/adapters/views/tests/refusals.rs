//! Pruebas de cómo cruzan a la ventana de sede los rechazos y sus situaciones.

use super::super::{Moment, RefusalSituationView, SiteErrandView};
use crate::site::application::errand::ServiceRefusal;
use crate::site::domain::batch_error::{BatchError, Situation as BatchSituation};
use crate::site::domain::protocol::RefusalSituation;
use crate::site::domain::triphase_server::TriphaseServerError;

#[test]
fn a_refusal_without_a_channel_crosses_with_its_situation_and_its_detail_led_by_its_code() {
    let refusal = crate::site::domain::protocol::Refusal::new(
        crate::site::domain::protocol::SafCode::UnsupportedProcedure,
        "la sede declara la version de protocolo 3",
    )
    .because(RefusalSituation::UnsupportedProtocolVersion);

    assert_eq!(
        serde_json::to_value(SiteErrandView::refused(&refusal)).expect("el rechazo cruza"),
        serde_json::json!({
            "origin": null,
            "stage": {
                "kind": "outcome",
                "outcome": {
                    "kind": "refused",
                    "situation": "unsupportedProtocolVersion",
                    "detail": "SAF_21: la sede declara la version de protocolo 3",
                    "server": null,
                },
            },
        })
    );
}

#[test]
fn a_refusal_shown_before_it_is_answered_crosses_as_the_refused_outcome() {
    let refusal = crate::site::domain::protocol::Refusal::params("el id no es alfanumerico");

    assert_eq!(
        SiteErrandView::from(&Moment::ShowingTheRefusal(refusal.clone())),
        SiteErrandView::refused(&refusal)
    );
}

#[test]
fn a_service_with_an_untrusted_certificate_crosses_with_its_own_situation_and_its_server() {
    let refused = ServiceRefusal::Batch(BatchError::untrusted(
        "presigner.example",
        "el certificado del servidor presigner.example no es de confianza",
    ));

    assert_eq!(
        serde_json::to_value(SiteErrandView::from(&Moment::ShowingTheServiceRefusal(
            refused
        )))
        .expect("el rechazo cruza"),
        serde_json::json!({
            "origin": null,
            "stage": {
                "kind": "outcome",
                "outcome": {
                    "kind": "refused",
                    "situation": "untrustedServerCertificate",
                    "detail": "SAF_26: el certificado del servidor presigner.example no es de confianza",
                    "server": "presigner.example",
                },
            },
        })
    );
}

#[test]
fn a_triphase_server_with_an_untrusted_certificate_crosses_with_its_situation_and_its_server() {
    let refused = ServiceRefusal::Triphase(TriphaseServerError::untrusted(
        "sede.example",
        "el certificado del servidor sede.example no es de confianza",
    ));

    let view = serde_json::to_value(SiteErrandView::from(&Moment::ShowingTheServiceRefusal(
        refused,
    )))
    .expect("el rechazo cruza");

    assert_eq!(
        view["stage"]["outcome"]["situation"],
        "untrustedServerCertificate"
    );
    assert_eq!(view["stage"]["outcome"]["server"], "sede.example");
    assert_eq!(
        view["stage"]["outcome"]["detail"],
        "SAF_09: el certificado del servidor sede.example no es de confianza"
    );
}

#[test]
fn each_batch_situation_crosses_as_its_own_view() {
    for (situation, expected) in [
        (
            BatchSituation::PresignerUnreachable,
            RefusalSituationView::BatchPresignerUnreachable,
        ),
        (
            BatchSituation::PostsignerUnreachable,
            RefusalSituationView::BatchPostsignerUnreachable,
        ),
        (
            BatchSituation::InvalidPresignResponse,
            RefusalSituationView::BatchInvalidPresignResponse,
        ),
        (
            BatchSituation::InvalidPostsignResponse,
            RefusalSituationView::BatchInvalidPostsignResponse,
        ),
        (
            BatchSituation::UntrustedServerCertificate,
            RefusalSituationView::UntrustedServerCertificate,
        ),
    ] {
        assert_eq!(RefusalSituationView::from(situation), expected);
    }
}

#[test]
fn each_refusal_situation_crosses_as_its_own_view() {
    for (situation, expected) in [
        (
            RefusalSituation::AppendedSignaturePage,
            RefusalSituationView::AppendedSignaturePage,
        ),
        (
            RefusalSituation::UnsupportedFilter,
            RefusalSituationView::UnsupportedFilter,
        ),
        (
            RefusalSituation::UnsupportedProtocolVersion,
            RefusalSituationView::UnsupportedProtocolVersion,
        ),
        (
            RefusalSituation::MissingFormat,
            RefusalSituationView::MissingFormat,
        ),
        (
            RefusalSituation::UnsupportedKeyStore,
            RefusalSituationView::UnsupportedKeyStore,
        ),
        (
            RefusalSituation::ErrandInFlight,
            RefusalSituationView::ErrandInFlight,
        ),
        (
            RefusalSituation::PortsTaken,
            RefusalSituationView::PortsTaken,
        ),
        (
            RefusalSituation::InvoiceMultisignature,
            RefusalSituationView::InvoiceMultisignature,
        ),
        (
            RefusalSituation::UnsupportedCountersignature,
            RefusalSituationView::UnsupportedCountersignature,
        ),
        (
            RefusalSituation::EmptyServlet,
            RefusalSituationView::EmptyServlet,
        ),
        (RefusalSituation::Unknown, RefusalSituationView::Unknown),
    ] {
        assert_eq!(RefusalSituationView::from(situation), expected);
    }
}

#[test]
fn a_dat_refused_for_an_untrusted_server_crosses_with_its_situation_and_its_server() {
    use crate::site::domain::protocol::{Parameter, Refusal};
    let refusal =
        Refusal::untrusted_download(Parameter::Data, "sede.example", "no es de confianza");

    let view = serde_json::to_value(SiteErrandView::refused(&refusal)).expect("el rechazo cruza");

    assert_eq!(
        view["stage"]["outcome"]["situation"],
        "untrustedServerCertificate"
    );
    assert_eq!(view["stage"]["outcome"]["server"], "sede.example");
}
