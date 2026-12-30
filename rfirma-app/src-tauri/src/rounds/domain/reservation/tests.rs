use super::*;

const BASE: &str = "5468d8749d0a6249892ff88be1b7133032a14f36f4bd1f008f26aac9f6db81f3";

fn written(signer: &str, base: &str, nonce: &str) -> String {
    format!(r#"{{"signer":{signer},"base":"{base}","at":1000,"nonce":"{nonce}"}}"#)
}

#[test]
fn a_reservation_reads_back_as_it_was_written() {
    let reservation = Reservation {
        signer: 2,
        base: BASE.to_owned(),
        at: 1000,
        nonce: "0123456789abcdef".to_owned(),
    };

    let json = serde_json::to_vec(&reservation).expect("se escribe");

    assert!(Reservation::read(&json, 3) == Some(reservation));
}

#[test]
fn what_cannot_be_understood_is_not_a_reservation() {
    for content in [
        String::new(),
        "cancelado".to_owned(),
        written("3", BASE, "a"),
        written("-1", BASE, "a"),
        written("1", "corta", "a"),
        written("1", BASE, &"a".repeat(100)),
    ] {
        assert!(
            Reservation::read(content.as_bytes(), 3).is_none(),
            "{content}"
        );
    }
}

#[test]
fn it_lasts_ten_minutes_and_a_tenth_more_and_no_more_than_a_minute_ahead() {
    let reservation = Reservation {
        signer: 0,
        base: BASE.to_owned(),
        at: 10_000,
        nonce: String::new(),
    };

    for (now, expired) in [
        (10_000, false),
        (10_660, false),
        (10_661, true),
        (9_940, false),
        (9_939, true),
        (0, true),
        (u64::MAX, true),
    ] {
        assert_eq!(reservation.has_expired(600, now), expired, "a las {now}");
    }
}
