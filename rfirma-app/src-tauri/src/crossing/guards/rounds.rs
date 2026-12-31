//! Lo que cruza de la firma conjunta, para la guarda de rutas (ADR-0011).

use super::Serialised;
use crate::rounds::adapters::views::{CreatedRoundView, RoundOrganizerView, RoundSharingView};
use crate::rounds::domain::key::{RoundKey, RoundLink};
use crate::rounds::domain::round::CreatedRound;
use crate::rounds::{Organizer, Sharing};

pub(super) fn crossings_of_a_round() -> Vec<Serialised> {
    let sharing = RoundSharingView::from(Sharing::of(
        b"%PDF-1.7\n",
        Organizer::Signing("SOLER GIL MARTA".to_owned()),
    ));
    let organizer: &RoundOrganizerView = &sharing.organizer;
    vec![
        Serialised::of("RoundOrganizerView", organizer),
        Serialised::of("RoundSharingView", &sharing),
        Serialised::of("CreatedRoundView", &a_created_round()),
    ]
}

/// Una ronda recién creada, con un enlace cualquiera.
fn a_created_round() -> CreatedRoundView {
    CreatedRound {
        link: RoundLink {
            invitation: "1fake".to_owned(),
            key: RoundKey::generated().expect("hay aleatoriedad"),
        },
        expires_at: 1_700_000_000,
    }
    .into()
}
