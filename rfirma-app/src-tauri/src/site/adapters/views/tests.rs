use super::{CounterTarget, Format, LocalBatchItem, Moment, SignatureRound, SignatureRoundView};
use super::{DocumentTypeView, NoCertificateView, NoChannelView, SiteErrandView};
use crate::signing::domain::bridge::XadesVariant;
use crate::site::application::errand::ReceivedDocument;
use crate::site::domain::connection_signs::ProbableCause;
use crate::site::domain::protocol::DocumentType;
use crate::site::domain::site_origin::SiteOrigin;

mod refusals;

#[test]
fn the_dead_ends_cross_named_and_never_written_out() {
    assert_eq!(
        serde_json::to_value(SiteErrandView::no_channel(NoChannelView::ChannelNotOpened))
            .expect("el callejon cruza"),
        serde_json::json!({
            "origin": null,
            "stage": { "kind": "noChannel", "reason": "channelNotOpened" },
        })
    );
    assert_eq!(
        serde_json::to_value(SiteErrandView::no_channel(NoChannelView::LocalCaMissing))
            .expect("el callejon cruza"),
        serde_json::json!({
            "origin": null,
            "stage": { "kind": "noChannel", "reason": "localCaMissing" },
        })
    );
    assert_eq!(
        serde_json::to_value(SiteErrandView::without_certificates(
            NoCertificateView::None,
            0
        ))
        .expect("el callejon cruza"),
        serde_json::json!({
            "origin": null,
            "stage": { "kind": "noCertificate", "reason": "none", "owned": 0 },
        })
    );
}

#[test]
fn saving_and_loading_cross_with_the_name_and_never_a_path() {
    assert_eq!(
        serde_json::to_value(SiteErrandView::from(&Moment::Saving {
            filename: Some("firma.pdf".to_owned())
        }))
        .expect("cruza"),
        serde_json::json!({
            "origin": null,
            "stage": { "kind": "saving", "filename": "firma.pdf" },
        })
    );
    assert_eq!(
        serde_json::to_value(SiteErrandView::from(&Moment::Loading { multiple: true }))
            .expect("cruza"),
        serde_json::json!({
            "origin": null,
            "stage": { "kind": "loading", "multiple": true },
        })
    );
}

#[test]
fn the_old_web_client_warning_crosses_named() {
    assert_eq!(
        serde_json::to_value(SiteErrandView::from(&Moment::OldWebClient)).expect("el aviso cruza"),
        serde_json::json!({ "origin": null, "stage": { "kind": "oldWebClient" } })
    );
}

fn a_received(name: Option<&str>, bytes: &[u8]) -> ReceivedDocument {
    ReceivedDocument::kept_as("doc-1".to_owned(), name.map(str::to_owned), bytes)
}

fn consenting_to(document: ReceivedDocument) -> serde_json::Value {
    let view = SiteErrandView::from(&Moment::AskingToSign {
        document,
        format: Format::Cades,
        round: SignatureRound::First,
        certificates: Vec::new(),
        not_accepted: 0,
        already_chosen: None,
        without_asking: false,
        sha1_allowed: false,
        sha1_to_allow: false,
        precalculated_hash: false,
        through_the_site_server: false,
    });
    serde_json::to_value(&view).expect("serializa")["stage"].clone()
}

#[test]
fn the_consent_crosses_the_handle_the_proposed_name_the_detected_type_and_the_sha256() {
    let stage = consenting_to(a_received(Some("informe.pdf"), b"%PDF-1.7\n"));

    assert_eq!(stage["document"], serde_json::json!("doc-1"));
    assert_eq!(stage["name"], serde_json::json!("informe.pdf"));
    assert_eq!(stage["detected"], serde_json::json!("pdf"));
    assert_eq!(
        stage["sha256"],
        serde_json::json!("0716f9264c9fe19f5d7455276107f3ddcc1d3497f63d60689a73558ae8a1bf5e")
    );
}

#[test]
fn a_document_without_a_proposed_name_or_a_known_type_crosses_as_such() {
    let stage = consenting_to(a_received(None, &[0x00, 0x01, 0x02]));

    assert_eq!(stage["name"], serde_json::Value::Null);
    assert_eq!(stage["detected"], serde_json::json!("unknown"));
}

#[test]
fn the_round_crosses_named_as_the_site_asked_for_it() {
    let view = SiteErrandView::from(&Moment::AskingToSign {
        document: a_received(None, b"%PDF-1.7\n"),
        format: Format::Pades,
        round: SignatureRound::Again,
        certificates: Vec::new(),
        not_accepted: 0,
        already_chosen: None,
        without_asking: false,
        sha1_allowed: false,
        sha1_to_allow: false,
        precalculated_hash: false,
        through_the_site_server: false,
    });

    assert_eq!(
        serde_json::to_value(&view).expect("serializa")["stage"]["round"],
        serde_json::to_value(SignatureRoundView::Cosign).expect("serializa")
    );
}

#[test]
fn the_consent_crosses_whether_sha1_is_allowed_and_whether_the_site_server_prepares_the_signature()
{
    for allowed in [true, false] {
        let view = SiteErrandView::from(&Moment::AskingToSign {
            document: a_received(None, b"%PDF-1.7\n"),
            format: Format::Cades,
            round: SignatureRound::First,
            certificates: Vec::new(),
            not_accepted: 0,
            already_chosen: None,
            without_asking: false,
            sha1_allowed: allowed,
            sha1_to_allow: false,
            precalculated_hash: false,
            through_the_site_server: !allowed,
        });

        let stage = serde_json::to_value(&view).expect("serializa")["stage"].clone();
        assert_eq!(stage["sha1Allowed"], serde_json::json!(allowed));
        assert_eq!(stage["throughTheSiteServer"], serde_json::json!(!allowed));
    }
}

#[test]
fn a_countersignature_crosses_with_its_own_label_and_target() {
    let view = SiteErrandView::from(&Moment::AskingToSign {
        document: a_received(None, b"%PDF-1.7\n"),
        format: Format::Cades,
        round: SignatureRound::Counter {
            target: CounterTarget::Leafs,
        },
        certificates: Vec::new(),
        not_accepted: 0,
        already_chosen: None,
        without_asking: false,
        sha1_allowed: false,
        sha1_to_allow: false,
        precalculated_hash: false,
        through_the_site_server: false,
    });

    assert_eq!(
        serde_json::to_value(&view).expect("serializa")["stage"]["round"],
        serde_json::json!({ "kind": "counter", "target": "leafs" })
    );
}

#[test]
fn each_detected_type_crosses_with_its_own_camel_case_name() {
    for (detected, expected) in [
        (DocumentType::Pdf, "pdf"),
        (DocumentType::Xml, "xml"),
        (DocumentType::Invoice, "invoice"),
        (DocumentType::Png, "png"),
        (DocumentType::Jpeg, "jpeg"),
        (DocumentType::Gif, "gif"),
        (DocumentType::Webp, "webp"),
        (DocumentType::Odt, "odt"),
        (DocumentType::Ods, "ods"),
        (DocumentType::Odp, "odp"),
        (DocumentType::Docx, "docx"),
        (DocumentType::Xlsx, "xlsx"),
        (DocumentType::Pptx, "pptx"),
        (DocumentType::Zip, "zip"),
        (DocumentType::Text, "text"),
        (DocumentType::Unknown, "unknown"),
    ] {
        assert_eq!(
            serde_json::to_value(DocumentTypeView::from(detected)).unwrap(),
            expected
        );
    }
}

#[test]
fn both_batch_consents_cross_whether_sha1_is_signed_because_the_person_allows_it() {
    for allowed in [true, false] {
        for moment in [
            Moment::AskingToSignTheBatch {
                signs: 1,
                certificates: Vec::new(),
                not_accepted: 0,
                already_chosen: None,
                without_asking: false,
                sha1_allowed: allowed,
                sha1_to_allow: false,
            },
            Moment::AskingToSignTheLocalBatch {
                items: Vec::new(),
                certificates: Vec::new(),
                not_accepted: 0,
                already_chosen: None,
                without_asking: false,
                sha1_allowed: allowed,
                sha1_to_allow: false,
            },
        ] {
            let view = SiteErrandView::from(&moment);

            assert_eq!(
                serde_json::to_value(&view).expect("serializa")["stage"]["sha1Allowed"],
                serde_json::json!(allowed)
            );
        }
    }
}

#[test]
fn the_batch_consent_crosses_with_how_many_signs_it_has_and_who_is_already_chosen() {
    assert_eq!(
        serde_json::to_value(SiteErrandView::from(&Moment::AskingToSignTheBatch {
            signs: 3,
            certificates: Vec::new(),
            not_accepted: 0,
            already_chosen: Some("una-asa".to_owned()),
            without_asking: true,
            sha1_allowed: false,
            sha1_to_allow: false,
        }))
        .expect("el consentimiento del lote cruza"),
        serde_json::json!({
            "origin": null,
            "stage": {
                "kind": "askingToSignTheBatch",
                "signs": 3,
                "certificates": [],
                "narrowed": false,
                "notAccepted": 0,
                "alreadyChosen": "una-asa",
                "withoutAsking": true,
                "sha1Allowed": false,
                "sha1ToAllow": false,
            },
        })
    );
    assert_eq!(
        serde_json::to_value(SiteErrandView::from(&Moment::AskingToSignTheBatch {
            signs: 1,
            certificates: Vec::new(),
            not_accepted: 0,
            already_chosen: None,
            without_asking: false,
            sha1_allowed: false,
            sha1_to_allow: false,
        }))
        .expect("el consentimiento del lote cruza"),
        serde_json::json!({
            "origin": null,
            "stage": {
                "kind": "askingToSignTheBatch",
                "signs": 1,
                "certificates": [],
                "narrowed": false,
                "notAccepted": 0,
                "alreadyChosen": null,
                "withoutAsking": false,
                "sha1Allowed": false,
                "sha1ToAllow": false,
            },
        })
    );
}

#[test]
fn the_local_batch_consent_crosses_each_item_with_its_handle_name_type_and_sha256() {
    assert_eq!(
        serde_json::to_value(SiteErrandView::from(&Moment::AskingToSignTheLocalBatch {
            items: vec![
                LocalBatchItem {
                    id: "001".to_owned(),
                    document: ReceivedDocument::kept_as(
                        "doc-1".to_owned(),
                        Some("001".to_owned()),
                        b"%PDF-1.7\n",
                    ),
                    format: Format::Pades,
                    round: SignatureRound::First,
                    precalculated_hash: false,
                },
                LocalBatchItem {
                    id: "002".to_owned(),
                    document: ReceivedDocument::kept_as(
                        "doc-2".to_owned(),
                        Some("002".to_owned()),
                        &[0x00, 0x01, 0x02],
                    ),
                    format: Format::Cades,
                    round: SignatureRound::Again,
                    precalculated_hash: true,
                },
            ],
            certificates: Vec::new(),
            not_accepted: 0,
            already_chosen: None,
            without_asking: false,
            sha1_allowed: false,
            sha1_to_allow: false,
        }))
        .expect("el consentimiento del lote local cruza"),
        serde_json::json!({
            "origin": null,
            "stage": {
                "kind": "askingToSignTheLocalBatch",
                "items": [
                    {
                        "id": "001",
                        "document": "doc-1",
                        "name": "001",
                        "detected": "pdf",
                        "sha256": "0716f9264c9fe19f5d7455276107f3ddcc1d3497f63d60689a73558ae8a1bf5e",
                        "signing": "pdf",
                        "round": { "kind": "sign" },
                        "precalculatedHash": false,
                    },
                    {
                        "id": "002",
                        "document": "doc-2",
                        "name": "002",
                        "detected": "unknown",
                        "sha256": "ae4b3280e56e2faf83f414a6e3dabe9d5fbe18976544c05fed121accb85b53fc",
                        "signing": "challenge",
                        "round": { "kind": "cosign" },
                        "precalculatedHash": true,
                    },
                ],
                "certificates": [],
                "narrowed": false,
                "notAccepted": 0,
                "alreadyChosen": null,
                "withoutAsking": false,
                "sha1Allowed": false,
                "sha1ToAllow": false,
            },
        })
    );
}

#[test]
fn what_is_signed_crosses_named_after_the_format_the_site_asked_for() {
    for (format, expected) in [
        (Format::Pades, "pdf"),
        (Format::Cades, "challenge"),
        (Format::CadesAsicS, "challenge"),
        (Format::Cms, "challenge"),
        (Format::Xades(XadesVariant::Detached), "xml"),
        (Format::Xades(XadesVariant::Enveloping), "xml"),
        (Format::Xades(XadesVariant::Enveloped), "xml"),
        (Format::Xades(XadesVariant::AsicS), "xml"),
        (Format::FacturaE, "invoice"),
    ] {
        let view = SiteErrandView::from(&Moment::AskingToSign {
            document: a_received(None, b"%PDF-1.7\n"),
            format,
            round: SignatureRound::First,
            certificates: Vec::new(),
            not_accepted: 0,
            already_chosen: None,
            without_asking: false,
            sha1_allowed: false,
            sha1_to_allow: false,
            precalculated_hash: false,
            through_the_site_server: false,
        });

        assert_eq!(
            serde_json::to_value(&view).expect("serializa")["stage"]["signing"],
            serde_json::json!(expected),
            "format={format}"
        );
    }
}

#[test]
fn unreachable_crosses_with_its_probable_cause_or_none() {
    for (cause, expected) in [
        (None, serde_json::Value::Null),
        (
            Some(ProbableCause::ChromiumPermission {
                prompt_pending: true,
            }),
            serde_json::json!({ "kind": "chromiumPermission", "promptPending": true }),
        ),
        (
            Some(ProbableCause::FirefoxPermission),
            serde_json::json!({ "kind": "firefoxPermission" }),
        ),
        (
            Some(ProbableCause::LocalCaNotRecognised),
            serde_json::json!({ "kind": "localCaNotRecognised" }),
        ),
    ] {
        assert_eq!(
            serde_json::to_value(SiteErrandView::from(&Moment::Unreachable(cause))).expect("cruza"),
            serde_json::json!({
                "origin": null,
                "stage": { "kind": "unreachable", "probableCause": expected },
            })
        );
    }
}

#[test]
fn the_confirming_moment_crosses_with_the_message_code_of_the_original() {
    let view = SiteErrandView::from(&Moment::AskingToConfirm {
        message_code: "ProtocolLauncher.65".to_owned(),
    });

    assert_eq!(
        serde_json::to_value(view).expect("el momento cruza"),
        serde_json::json!({
            "origin": null,
            "stage": { "kind": "askingToConfirm", "messageCode": "ProtocolLauncher.65" },
        })
    );
}

#[test]
fn the_area_moment_crosses_with_the_handle_of_the_document() {
    let view = SiteErrandView::from(&Moment::MarkingTheArea {
        document: "doc-1".to_owned(),
    });

    assert_eq!(
        serde_json::to_value(view).expect("el momento cruza"),
        serde_json::json!({
            "origin": null,
            "stage": { "kind": "markingTheArea", "document": "doc-1" },
        })
    );
}

#[test]
fn a_named_origin_crosses_with_the_moment_it_attributes_it_to() {
    let origin = SiteOrigin::from_header(Some("https://sede.ejemplo.gob.es"));
    let view = SiteErrandView::of(
        &Moment::MarkingTheArea {
            document: "doc-1".to_owned(),
        },
        &origin,
    );

    assert_eq!(
        serde_json::to_value(view).expect("el momento cruza"),
        serde_json::json!({
            "origin": "sede.ejemplo.gob.es",
            "stage": { "kind": "markingTheArea", "document": "doc-1" },
        })
    );
}

#[test]
fn an_absent_origin_crosses_null_through_the_same_conversion() {
    let view = SiteErrandView::of(&Moment::Waiting, &SiteOrigin::absent());

    assert_eq!(
        serde_json::to_value(view).expect("el momento cruza"),
        serde_json::json!({ "origin": null, "stage": { "kind": "waiting" } })
    );
}

#[test]
fn the_four_consents_cross_whether_the_site_narrowed_the_list_and_how_many_it_does_not_accept() {
    for (not_accepted, narrowed) in [(0_usize, false), (2, true)] {
        for moment in [
            Moment::AskingForConsent {
                certificates: Vec::new(),
                not_accepted,
            },
            Moment::AskingToSign {
                document: a_received(None, b"%PDF-1.7\n"),
                format: Format::Cades,
                round: SignatureRound::First,
                certificates: Vec::new(),
                not_accepted,
                already_chosen: None,
                without_asking: false,
                sha1_allowed: false,
                sha1_to_allow: false,
                precalculated_hash: false,
                through_the_site_server: false,
            },
            Moment::AskingToSignTheBatch {
                signs: 1,
                certificates: Vec::new(),
                not_accepted,
                already_chosen: None,
                without_asking: false,
                sha1_allowed: false,
                sha1_to_allow: false,
            },
            Moment::AskingToSignTheLocalBatch {
                items: Vec::new(),
                certificates: Vec::new(),
                not_accepted,
                already_chosen: None,
                without_asking: false,
                sha1_allowed: false,
                sha1_to_allow: false,
            },
        ] {
            let stage =
                &serde_json::to_value(SiteErrandView::from(&moment)).expect("serializa")["stage"];

            assert_eq!(stage["narrowed"], serde_json::json!(narrowed), "{moment:?}");
            assert_eq!(
                stage["notAccepted"],
                serde_json::json!(not_accepted),
                "{moment:?}"
            );
        }
    }
}
