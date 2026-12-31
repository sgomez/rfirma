//! La regla con la que todos leen lo mismo: qué versión vale, quién ha firmado y quién está firmando (ADR-0056).

use super::error::RoundError;
use super::reservation::Reservation;
use super::version::sha256_of;

/// Cómo está un fichero de reserva.
pub enum TurnState {
    /// Nadie lo ha escrito.
    Free,
    /// No sirve: gastado sin guardar nada, sin descifrar o sin entender.
    Wasted,
    /// Alguien ha reservado.
    Reserved(Reservation),
}

/// Lo que hay en el fichero de firma de una reserva.
pub enum Signature {
    /// Nada todavía.
    Missing,
    /// Algo que no es una firma sobre la versión anterior.
    Rejected,
    /// Una versión que extiende a la anterior.
    Extends(Vec<u8>),
}

/// De dónde salen las reservas y las firmas de una ronda.
pub trait Turns {
    /// La reserva de ese turno.
    fn reservation(&self, turn: usize) -> Result<TurnState, RoundError>;

    /// La firma de ese turno, juzgada contra la versión anterior.
    fn signature(&self, turn: usize, previous: &[u8]) -> Result<Signature, RoundError>;

    /// La hora de Google, en segundos desde 1970.
    fn now(&self) -> u64;
}

/// Una firma que cuenta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signed {
    /// La posición de quien firmó entre los firmantes.
    pub signer: usize,
    /// El turno en el que la subió.
    pub turn: usize,
    /// Dónde acaba su versión dentro de la última, que conserva todos sus bytes.
    pub ends_at: usize,
}

/// Cómo va una ronda.
pub struct Standing {
    /// La última versión que cuenta.
    pub latest: Vec<u8>,
    /// Dónde acaba el original dentro de la última versión.
    pub original_ends_at: usize,
    /// Las firmas que cuentan, en su orden y sin las que ya llevaba el original.
    pub signed: Vec<Signed>,
    /// La reserva de quien está firmando.
    pub signing: Option<Reservation>,
    /// Si la última reserva sigue sin su firma, que cuenta aunque llegue después de caducar.
    pub awaits_a_signature: bool,
    /// El turno que se puede reservar, si nadie está firmando y queda alguno.
    pub free: Option<usize>,
    /// El primer turno sin escribir, también si alguien está firmando.
    pub unwritten: Option<usize>,
}

/// Cómo va la ronda de ese original, con tantos turnos y reservas que duran `lasts` segundos.
pub fn settle(
    original: Vec<u8>,
    turns: usize,
    lasts: u64,
    round: &dyn Turns,
) -> Result<Standing, RoundError> {
    let original_ends_at = original.len();
    let mut chain = Chain::from(original);
    let mut pending: Option<Pending> = None;
    let mut unwritten = None;
    for turn in 0..turns {
        let reservation = match round.reservation(turn)? {
            TurnState::Free => {
                unwritten = Some(turn);
                break;
            }
            TurnState::Wasted => continue,
            TurnState::Reserved(reservation) => reservation,
        };
        if reservation.base != chain.latest_sha256 {
            let Some(before) = pending.as_mut() else {
                continue;
            };
            let (signer, turn) = (before.reservation.signer, before.turn);
            match before.signature(round, &chain.latest)? {
                Signature::Extends(version) if sha256_of(version) == reservation.base => {
                    chain.grow(signer, turn, std::mem::take(version));
                }
                _ => continue,
            }
        }
        pending = Some(Pending::on(turn, reservation));
    }
    let (signing, awaits_a_signature) = still_signing(pending, &mut chain, lasts, round)?;
    Ok(Standing {
        latest: chain.latest,
        original_ends_at,
        signed: chain.signed,
        free: unwritten.filter(|_| signing.is_none()),
        unwritten,
        signing,
        awaits_a_signature,
    })
}

/// La última reserva, si sigue en pie, y si le falta su firma; si ya está, cuenta.
fn still_signing(
    pending: Option<Pending>,
    chain: &mut Chain,
    lasts: u64,
    round: &dyn Turns,
) -> Result<(Option<Reservation>, bool), RoundError> {
    let Some(mut last) = pending else {
        return Ok((None, false));
    };
    let (signer, turn) = (last.reservation.signer, last.turn);
    match last.signature(round, &chain.latest)? {
        Signature::Extends(version) => {
            chain.grow(signer, turn, std::mem::take(version));
            Ok((None, false))
        }
        Signature::Rejected => Ok((None, false)),
        Signature::Missing => {
            let expired = last.reservation.has_expired(lasts, round.now());
            Ok(((!expired).then_some(last.reservation), true))
        }
    }
}

/// Las versiones que cuentan, cada una sobre la anterior.
struct Chain {
    latest: Vec<u8>,
    latest_sha256: String,
    signed: Vec<Signed>,
}

impl Chain {
    fn from(original: Vec<u8>) -> Self {
        Self {
            latest_sha256: sha256_of(&original),
            latest: original,
            signed: Vec::new(),
        }
    }

    fn grow(&mut self, signer: usize, turn: usize, version: Vec<u8>) {
        self.signed.push(Signed {
            signer,
            turn,
            ends_at: version.len(),
        });
        self.latest_sha256 = sha256_of(&version);
        self.latest = version;
    }
}

/// La última reserva sobre la versión que vale, con su firma leída como mucho una vez.
struct Pending {
    turn: usize,
    reservation: Reservation,
    signature: Option<Signature>,
}

impl Pending {
    fn on(turn: usize, reservation: Reservation) -> Self {
        Self {
            turn,
            reservation,
            signature: None,
        }
    }

    fn signature(
        &mut self,
        round: &dyn Turns,
        previous: &[u8],
    ) -> Result<&mut Signature, RoundError> {
        let read = match self.signature.take() {
            Some(read) => read,
            None => round.signature(self.turn, previous)?,
        };
        Ok(self.signature.insert(read))
    }
}

#[cfg(test)]
mod tests;
