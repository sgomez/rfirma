//! Quién es la persona en una ronda abierta; ayuda, no comprueba nada y no mira el nombre del certificado.

use crate::identity::domain::certificate::TokenCertificate;
use crate::rounds::application::admission::is_of;
use crate::rounds::application::opening::OpenRound;

/// Quién es la persona.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Participant {
    /// Su certificado ya firmó en esta ronda, como esa persona.
    AlreadySigned(usize),
    /// Es esa persona y le falta firmar.
    ToSign(usize),
    /// Hay que preguntar.
    Unknown,
    /// La organiza sin firmar: no es ninguna de las que firman.
    NotASigner,
}

/// Quién es: la que firmó con ese certificado, la elegida, la recordada o la única que falta.
pub fn participant_of(
    round: &OpenRound,
    certificate: Option<&TokenCertificate>,
    chosen: Option<usize>,
    remembered: Option<usize>,
) -> Participant {
    if let Some(signer) = certificate.and_then(|certificate| who_signed_with(round, certificate)) {
        return Participant::AlreadySigned(signer);
    }
    let pending = round.pending();
    let still_pending = |person: &usize| pending.contains(person);
    let found = chosen
        .filter(still_pending)
        .or_else(|| remembered.filter(still_pending))
        .or_else(|| pending.first().copied().filter(|_| pending.len() == 1));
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
