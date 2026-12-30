use super::*;
use crate::identity::application::tests::an_rsa_certificate;
use crate::rounds::application::participant::tests::a_round_signed_by;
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
