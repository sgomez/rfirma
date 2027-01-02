use super::*;
use crate::identity::application::tests::an_rsa_certificate;
use crate::rounds::application::following::CheckedRound;
use crate::rounds::application::participant::tests::a_round_signed_by;
use crate::rounds::domain::remembered::LastKnown;
use crate::rounds::domain::reservation::Reservation;

#[test]
fn the_window_receives_how_each_person_is_doing_and_nothing_that_opens_the_round() {
    let ana = an_rsa_certificate("RUIZ SOTO ANA");
    let mut round = a_round_signed_by(&[(1, &ana)]);
    round.standing.signing = Some(Reservation {
        signer: 3,
        base: String::new(),
        at: 0,
        nonce: String::new(),
    });

    let view = serde_json::to_value(RoundView::of("asa".to_owned(), &round)).expect("se escribe");

    let signers: Vec<_> = view["signers"]
        .as_array()
        .expect("es una lista")
        .iter()
        .map(|signer| (signer["state"].as_str(), signer["signature"].as_u64()))
        .collect();
    assert_eq!(
        signers,
        [
            (Some("signed"), Some(0)),
            (Some("signed"), Some(1)),
            (Some("pending"), None),
            (Some("signing"), None),
        ]
    );
    assert_eq!(view["id"], "asa");
    assert_eq!(view["documentName"], "Contrato.pdf");
    assert_eq!(view["signers"][0]["organizer"], true);
    assert_eq!(view["signers"][1]["organizer"], false);
    assert_eq!(view["expiresAt"], 605_800);
    assert_eq!(view["expired"], false);
    assert_eq!(view["turnEndsAt"], 660);
    let link = round.link.to_string();
    let key = link.split_once('#').expect("lleva clave").1;
    assert!(!view.to_string().contains(key));
}

#[test]
fn the_window_tells_whoever_does_not_sign_from_whoever_has_to_be_asked() {
    for (participant, told) in [
        (Participant::AlreadySigned(1), (Some(1), true, true)),
        (Participant::ToSign(2), (Some(2), true, false)),
        (Participant::Unknown, (None, true, false)),
        (Participant::NotASigner, (None, false, false)),
    ] {
        let view = RoundParticipantView::from(participant);

        assert_eq!((view.signer, view.signs, view.signed), told);
    }
}

#[test]
fn the_window_receives_the_list_as_it_is_now_who_has_signed_and_what_is_complete() {
    let round = RememberedRound {
        id: "asa".to_owned(),
        document_name: "Contrato.pdf".to_owned(),
        signers: 3,
        organizer: Some(0),
        created_here: true,
        person: Some(0),
        expires_at: 0,
        last: LastKnown {
            signed: vec![0, 2],
            expired: false,
            shared: true,
        },
        news: true,
    };
    let news = RoundNews {
        rounds: vec![round],
        signed: vec![SomeoneSigned {
            id: "asa".to_owned(),
            document_name: "Contrato.pdf".to_owned(),
            name: "Luis Peña".to_owned(),
        }],
        completed: vec![CompletedRound {
            id: "otra".to_owned(),
            document_name: "Acta.pdf".to_owned(),
        }],
    };

    let view = serde_json::to_value(RoundNewsView::from(news)).expect("se escribe");

    assert_eq!(
        view,
        serde_json::json!({
            "rounds": [{
                "id": "asa",
                "documentName": "Contrato.pdf",
                "status": "awaitsOthers",
                "missing": 1,
                "news": true,
                "yours": true,
                "person": 0,
            }],
            "signed": [{ "id": "asa", "documentName": "Contrato.pdf", "name": "Luis Peña" }],
            "completed": [{ "id": "otra", "documentName": "Acta.pdf" }],
        })
    );
}

#[test]
fn the_window_receives_each_outcome_by_its_name() {
    let told = [
        (Outcome::Signed, "signed"),
        (Outcome::NotCounted, "notCounted"),
        (Outcome::Unknown, "unknown"),
        (Outcome::SomeoneElseIsSigning, "someoneElseIsSigning"),
        (Outcome::Cancelled, "cancelled"),
    ];

    for (outcome, name) in told {
        let view = serde_json::to_value(RoundOutcomeView::from(outcome)).expect("se escribe");

        assert_eq!(view, name);
    }
}

#[test]
fn the_window_receives_only_the_handle_and_how_each_check_went() {
    let outcomes = [
        ("una", CheckOutcome::Checked),
        ("otra", CheckOutcome::Offline),
        ("la otra", CheckOutcome::Failed),
    ];
    let check = RoundsCheck {
        rounds: outcomes
            .map(|(id, outcome)| CheckedRound {
                id: id.to_owned(),
                outcome,
            })
            .into(),
        news: None,
    };

    let view = serde_json::to_value(checked_rounds(&check)).expect("se escribe");

    assert_eq!(
        view,
        serde_json::json!([
            { "id": "una", "outcome": "checked" },
            { "id": "otra", "outcome": "offline" },
            { "id": "la otra", "outcome": "failed" },
        ])
    );
}
