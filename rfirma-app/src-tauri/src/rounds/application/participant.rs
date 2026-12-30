//! Quién es la persona en una ronda abierta según el certificado elegido; ayuda, no comprueba nada.

use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::holder::holder_of;
use crate::rounds::application::admission::is_of;
use crate::rounds::application::opening::OpenRound;
use crate::rounds::domain::person::probably;

/// Quién es la persona.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Participant {
    /// Su certificado ya firmó en esta ronda, como esa persona.
    AlreadySigned(usize),
    /// Es esa persona, propuesta o elegida, y le falta firmar.
    ToSign(usize),
    /// Hay que preguntar.
    Unknown,
}

/// Quién es con ese certificado; `chosen`, si la persona ya ha dicho quién es.
pub fn participant_of(
    round: &OpenRound,
    certificate: &TokenCertificate,
    chosen: Option<usize>,
) -> Participant {
    if let Some(signer) = who_signed_with(round, certificate) {
        return Participant::AlreadySigned(signer);
    }
    let pending = round.pending();
    let found = match chosen {
        Some(chosen) => Some(chosen).filter(|chosen| pending.contains(chosen)),
        None => {
            let (holder, _) = holder_of(certificate.subject().as_deref());
            probably(&holder, &round.invitation.signers, &pending)
        }
    };
    found.map_or(Participant::Unknown, Participant::ToSign)
}

fn who_signed_with(round: &OpenRound, certificate: &TokenCertificate) -> Option<usize> {
    let signatures = round.signatures.signatures();
    round
        .signed_at
        .iter()
        .position(|at| at.is_some_and(|at| is_of(&signatures[at], certificate)))
}

#[cfg(test)]
pub(in crate::rounds) mod tests;
