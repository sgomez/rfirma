use super::*;
use crate::rounds::domain::reservation::Reservation;

const ORIGINAL: &str = "original";
const NOW: u64 = 10_000;
const LONG_AGO: u64 = NOW - 661;
const TOO_SOON: u64 = NOW + 61;

/// Una fila de la tabla: quién reserva, sobre qué versión, cuándo, y qué hay en su fichero de firma.
#[derive(Clone, Copy)]
enum Row {
    Free,
    Wasted,
    By(usize, &'static str, u64, Sign),
}

#[derive(Clone, Copy)]
enum Sign {
    Nothing,
    Cancelled,
    /// Una versión que extiende a la que lleva delante si es la que dice.
    Over(&'static str, &'static str),
}

use Row::{By, Free, Wasted};
use Sign::{Cancelled, Nothing, Over};

struct Table(Vec<Row>);

impl Turns for Table {
    fn reservation(&self, turn: usize) -> Result<TurnState, RoundError> {
        Ok(match self.0[turn] {
            Free => TurnState::Free,
            Wasted => TurnState::Wasted,
            By(signer, base, at, _) => TurnState::Reserved(Reservation {
                signer,
                base: sha256_of(base.as_bytes()),
                at,
                nonce: String::new(),
            }),
        })
    }

    fn signature(&self, turn: usize, previous: &[u8]) -> Result<Signature, RoundError> {
        let By(_, _, _, sign) = self.0[turn] else {
            panic!("solo se mira la firma de quien ha reservado");
        };
        Ok(match sign {
            Nothing => Signature::Missing,
            Over(base, version) if base.as_bytes() == previous => {
                Signature::Extends(version.as_bytes().to_vec())
            }
            Cancelled | Over(..) => Signature::Rejected,
        })
    }

    fn now(&self) -> u64 {
        NOW
    }
}

struct Expected {
    latest: &'static str,
    signed: &'static [usize],
    signing: Option<usize>,
    free: Option<usize>,
}

#[expect(clippy::too_many_lines)]
fn table() -> Vec<(&'static str, Vec<Row>, Expected)> {
    let expected = |latest, signed, signing, free| Expected {
        latest,
        signed,
        signing,
        free,
    };
    vec![
        (
            "nadie ha reservado",
            vec![Free, Free],
            expected(ORIGINAL, &[], None, Some(0)),
        ),
        (
            "una persona esta firmando",
            vec![By(1, ORIGINAL, NOW, Nothing), Free],
            expected(ORIGINAL, &[], Some(1), None),
        ),
        (
            "ha firmado y nadie mas ha reservado",
            vec![By(1, ORIGINAL, NOW, Over(ORIGINAL, "v1")), Free],
            expected("v1", &[1], None, Some(1)),
        ),
        (
            "firma tarde, pero nadie ha reservado despues",
            vec![By(1, ORIGINAL, LONG_AGO, Over(ORIGINAL, "v1")), Free],
            expected("v1", &[1], None, Some(1)),
        ),
        (
            "la siguiente reserva da por buena la firma anterior",
            vec![
                By(1, ORIGINAL, LONG_AGO, Over(ORIGINAL, "v1")),
                By(2, "v1", NOW, Nothing),
                Free,
            ],
            expected("v1", &[1], Some(2), None),
        ),
        (
            "han firmado todos y no quedan reservas",
            vec![
                By(1, ORIGINAL, NOW, Over(ORIGINAL, "v1")),
                By(2, "v1", NOW, Over("v1", "v2")),
            ],
            expected("v2", &[1, 2], None, None),
        ),
        (
            "la firma que llega cuando otra persona ya ha reservado sobre la anterior no cuenta",
            vec![
                By(1, ORIGINAL, LONG_AGO, Over(ORIGINAL, "v1")),
                By(2, ORIGINAL, NOW, Nothing),
                Free,
            ],
            expected(ORIGINAL, &[], Some(2), None),
        ),
        (
            "y sigue sin contar cuando esa otra persona firma",
            vec![
                By(1, ORIGINAL, LONG_AGO, Over(ORIGINAL, "v1")),
                By(2, ORIGINAL, NOW, Over(ORIGINAL, "v2")),
                By(1, "v2", NOW, Nothing),
                Free,
            ],
            expected("v2", &[2], Some(1), None),
        ),
        (
            "quien reserva sobre una firma que ya no cuenta se salta",
            vec![
                By(1, ORIGINAL, LONG_AGO, Over(ORIGINAL, "v1")),
                By(2, ORIGINAL, NOW, Over(ORIGINAL, "v2")),
                By(1, "v1", NOW, Over("v1", "v3")),
                Free,
            ],
            expected("v2", &[2], None, Some(3)),
        ),
        (
            "la reserva abandonada caduca",
            vec![By(1, ORIGINAL, LONG_AGO, Nothing), Free],
            expected(ORIGINAL, &[], None, Some(1)),
        ),
        (
            "la de fecha futura no bloquea",
            vec![By(1, ORIGINAL, TOO_SOON, Nothing), Free],
            expected(ORIGINAL, &[], None, Some(1)),
        ),
        (
            "la que se suelta deja libre la siguiente",
            vec![By(1, ORIGINAL, NOW, Cancelled), Free],
            expected(ORIGINAL, &[], None, Some(1)),
        ),
        (
            "las ilegibles y las gastadas se saltan",
            vec![
                Wasted,
                By(1, ORIGINAL, NOW, Over(ORIGINAL, "v1")),
                Wasted,
                By(2, "v1", NOW, Nothing),
                Free,
            ],
            expected("v1", &[1], Some(2), None),
        ),
        (
            "una reserva sobre una version que nadie conoce se salta y no tapa a la que habia",
            vec![
                By(1, ORIGINAL, NOW, Nothing),
                By(2, "inventada", NOW, Over("inventada", "v9")),
                Free,
            ],
            expected(ORIGINAL, &[], Some(1), None),
        ),
        (
            "una firma que no extiende la ultima version no cuenta",
            vec![
                By(1, ORIGINAL, NOW, Over("otra", "v1")),
                By(2, "v1", NOW, Nothing),
                Free,
            ],
            expected(ORIGINAL, &[], None, Some(2)),
        ),
        (
            "todas gastadas y ninguna libre",
            vec![Wasted, By(1, ORIGINAL, LONG_AGO, Nothing)],
            expected(ORIGINAL, &[], None, None),
        ),
    ]
}

#[test]
fn everybody_reads_the_same_from_the_same_reservations() {
    for (what, rows, expected) in table() {
        let turns = rows.len();

        let standing = settle(ORIGINAL.as_bytes().to_vec(), turns, 600, &Table(rows))
            .unwrap_or_else(|error| panic!("{what}: {error}"));

        assert_eq!(standing.latest, expected.latest.as_bytes(), "{what}");
        let signed: Vec<usize> = standing.signed.iter().map(|signed| signed.signer).collect();
        assert_eq!(signed, expected.signed, "{what}");
        let signing = standing.signing.map(|reservation| reservation.signer);
        assert_eq!(signing, expected.signing, "{what}");
        assert_eq!(standing.free, expected.free, "{what}");
    }
}

#[test]
fn each_signature_knows_where_its_version_ends() {
    let rows = vec![
        By(2, ORIGINAL, NOW, Over(ORIGINAL, "original+1")),
        By(1, "original+1", NOW, Over("original+1", "original+1+22")),
    ];

    let standing = settle(ORIGINAL.as_bytes().to_vec(), 2, 600, &Table(rows)).expect("se lee");

    let ends: Vec<_> = standing
        .signed
        .iter()
        .map(|signed| signed.ends_at)
        .collect();
    assert_eq!(ends, [10, 13]);
}
