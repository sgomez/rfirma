//! Firmar en una ronda: reservar el turno, firmar solo con él tomado, publicar la firma y volver a leer la ronda antes de decir en qué ha quedado (ADR-0056).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::lock;
use crate::rounds::application::opening::OpenRound;
use crate::rounds::application::participant::Participant;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::invitation::WorkFile;
use crate::rounds::domain::reservation::Reservation;
use crate::rounds::domain::round::{RELEASED, SETTLING_SECONDS};
use crate::rounds::domain::version::sha256_of;
use crate::rounds::ports::LinkWriter;

const SETTLING: Duration = Duration::from_secs(SETTLING_SECONDS);

/// Entre cuánto se reparte la pausa de quien no ha conseguido el turno, en milisegundos.
const RETRY_FROM: u64 = 500;
const RETRY_SPREAD: u64 = 3500;

/// La versión con una firma más, o por qué no se ha firmado.
pub type SignedVersion<E> = Result<Vec<u8>, E>;

/// Por dónde va la firma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Reservando el turno.
    WaitingForTurn,
    /// Con el turno tomado, pidiendo el PIN y firmando.
    Signing,
    /// Subiendo la firma y volviendo a leer la ronda.
    Sending,
}

/// En qué ha quedado la firma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Se ha leído en la ronda y cuenta.
    Signed,
    /// No cuenta, y se puede repetir.
    NotCounted,
    /// Se ha enviado y no se sabe si ha llegado.
    Unknown,
    /// No se ha firmado: otra persona tiene el turno.
    SomeoneElseIsSigning,
    /// Se ha dejado de esperar el turno.
    Cancelled,
}

/// Con qué se lee, se escribe y se espera en una ronda.
pub struct RoundDesk<'a> {
    /// Dónde se escribe.
    pub writer: &'a dyn LinkWriter,
    /// La ronda tal como está ahora.
    pub read: &'a dyn Fn() -> Result<Arc<OpenRound>, RoundError>,
    /// Cómo se espera.
    pub wait: &'a dyn Fn(Duration),
}

impl RoundDesk<'_> {
    fn write(&self, round: &OpenRound, file: &WorkFile, content: &[u8]) -> Result<(), RoundError> {
        let encrypted = round.link.key.encrypt(content)?;
        self.writer.write(file, &encrypted);
        Ok(())
    }
}

/// El turno tomado por esta firma.
struct Held {
    turn: usize,
    reservation: Reservation,
}

impl Held {
    fn is_still_ours(&self, round: &OpenRound) -> bool {
        round.standing.signing.as_ref() == Some(&self.reservation)
    }

    fn is_overdue(&self, round: &OpenRound) -> bool {
        self.reservation
            .is_overdue(round.invitation.reservation_seconds, round.read_at)
    }

    /// Suelta el turno; si no se puede, caduca solo.
    fn release(&self, desk: &RoundDesk<'_>, round: &OpenRound) {
        let _ = desk.write(
            round,
            &round.invitation.turns[self.turn].signature,
            RELEASED,
        );
    }
}

enum Waited {
    Held(Held, Arc<OpenRound>),
    Over(Outcome),
}

/// Una firma ya enviada y la versión que tiene que verse en la ronda para que cuente.
struct Sent {
    held: Held,
    sha256: String,
    ends_at: usize,
}

enum Fate {
    Counted,
    Discarded,
    /// El turno sigue siendo suyo y su firma no se ve.
    Missing,
}

impl Sent {
    fn fate_in(&self, round: &OpenRound) -> Fate {
        let latest = &round.standing.latest;
        let counts = latest
            .get(..self.ends_at)
            .is_some_and(|version| sha256_of(version) == self.sha256);
        if counts {
            Fate::Counted
        } else if self.held.is_still_ours(round) {
            Fate::Missing
        } else {
            Fate::Discarded
        }
    }

    /// Qué ha sido de ella; con la reserva vencida, alguien puede estar reservando sobre la versión anterior y se mira dos veces.
    fn settled(&self, desk: &RoundDesk<'_>) -> Result<Fate, RoundError> {
        let round = (desk.read)()?;
        match self.fate_in(&round) {
            Fate::Discarded => return Ok(Fate::Discarded),
            Fate::Counted if !self.held.is_overdue(&round) => return Ok(Fate::Counted),
            Fate::Counted | Fate::Missing => {}
        }
        self.looked_at_later(desk)
    }

    fn looked_at_later(&self, desk: &RoundDesk<'_>) -> Result<Fate, RoundError> {
        (desk.wait)(SETTLING);
        Ok(self.fate_in((desk.read)()?.as_ref()))
    }
}

/// Lo que se está firmando en una ronda abierta: de una en una, con su cancelación y la firma que no se sabe si ha llegado.
#[derive(Default)]
pub struct Attempt {
    running: Mutex<Option<Sent>>,
    cancelled: Mutex<Arc<AtomicBool>>,
}

impl Attempt {
    /// Deja de esperar el turno de la última firma pedida; una vez tomado, ya no la para.
    pub fn cancel(&self) {
        lock(&self.cancelled).store(true, Ordering::SeqCst);
    }

    /// Toma el turno como quien diga `who`, firma con `sign` la última versión, la publica y dice en qué ha quedado.
    pub fn sign<E: From<RoundError>>(
        &self,
        desk: &RoundDesk<'_>,
        who: &dyn Fn(&OpenRound) -> Participant,
        tell: &dyn Fn(Step),
        sign: &dyn Fn(&[u8]) -> SignedVersion<E>,
    ) -> Result<Outcome, E> {
        let cancelled = Arc::new(AtomicBool::new(false));
        *lock(&self.cancelled) = Arc::clone(&cancelled);
        let mut in_doubt = lock(&self.running);

        tell(Step::WaitingForTurn);
        let (held, round) = match the_turn(desk, who, &cancelled)? {
            Waited::Held(held, round) => (held, round),
            Waited::Over(outcome) => {
                if outcome == Outcome::Signed {
                    *in_doubt = None;
                }
                return Ok(outcome);
            }
        };
        tell(Step::Signing);
        let version = sign(&round.standing.latest).inspect_err(|_| held.release(desk, &round))?;
        let now = (desk.read)().inspect_err(|_| held.release(desk, &round))?;
        if !held.is_still_ours(&now) {
            return Ok(Outcome::NotCounted);
        }
        if held.is_overdue(&now) {
            held.release(desk, &now);
            return Ok(Outcome::NotCounted);
        }
        tell(Step::Sending);
        let sent = Sent {
            sha256: sha256_of(&version),
            ends_at: version.len(),
            held,
        };
        let file = &now.invitation.turns[sent.held.turn].signature;
        desk.write(&now, file, &version)?;
        let outcome = match sent.settled(desk) {
            Ok(Fate::Counted) => Outcome::Signed,
            Ok(Fate::Discarded) => Outcome::NotCounted,
            Err(gone) if gone.situation() == Situation::LinkGone => return Err(gone.into()),
            Ok(Fate::Missing) | Err(_) => Outcome::Unknown,
        };
        *in_doubt = (outcome == Outcome::Unknown).then_some(sent);
        Ok(outcome)
    }

    /// Si cuenta la firma que no se sabía si había llegado; si no se ve, suelta el turno para que ya no pueda llegar.
    pub fn check(&self, desk: &RoundDesk<'_>) -> Result<Outcome, RoundError> {
        let mut in_doubt = lock(&self.running);
        let sent = in_doubt.as_ref().ok_or_else(|| {
            RoundError::new(Situation::Unexpected, "no hay ninguna firma por comprobar")
        })?;
        let mut fate = sent.settled(desk)?;
        if matches!(fate, Fate::Missing) {
            sent.held.release(desk, (desk.read)()?.as_ref());
            fate = sent.looked_at_later(desk)?;
        }
        *in_doubt = None;
        Ok(match fate {
            Fate::Counted => Outcome::Signed,
            Fate::Discarded | Fate::Missing => Outcome::NotCounted,
        })
    }
}

/// Reserva hasta que el turno es de quien firma; solo cuenta lo que se lee, pasada la espera.
fn the_turn(
    desk: &RoundDesk<'_>,
    who: &dyn Fn(&OpenRound) -> Participant,
    cancelled: &AtomicBool,
) -> Result<Waited, RoundError> {
    loop {
        let round = (desk.read)()?;
        let signer = match who(&round) {
            Participant::AlreadySigned(_) => return Ok(Waited::Over(Outcome::Signed)),
            Participant::ToSign(signer) => signer,
            Participant::Unknown => {
                let detail = "no se sabe quien firma";
                return Err(RoundError::new(Situation::WhoIsSigning, detail));
            }
            Participant::NotASigner => {
                let detail = "quien organiza sin firmar no firma";
                return Err(RoundError::new(Situation::Unexpected, detail));
            }
        };
        if cancelled.load(Ordering::SeqCst) {
            return Ok(Waited::Over(Outcome::Cancelled));
        }
        if round.has_expired() {
            return Err(RoundError::new(Situation::Expired, "la ronda ha caducado"));
        }
        if round.is_someone_else_signing(signer) {
            return Ok(Waited::Over(Outcome::SomeoneElseIsSigning));
        }
        let held = reserved(desk, &round, signer)?;
        (desk.wait)(SETTLING);
        let round = (desk.read)().inspect_err(|_| held.release(desk, &round))?;
        if held.is_still_ours(&round) {
            if cancelled.load(Ordering::SeqCst) {
                held.release(desk, &round);
                return Ok(Waited::Over(Outcome::Cancelled));
            }
            return Ok(Waited::Held(held, round));
        }
        if !cancelled.load(Ordering::SeqCst) && !round.is_someone_else_signing(signer) {
            (desk.wait)(a_random_pause()?);
        }
    }
}

fn reserved(desk: &RoundDesk<'_>, round: &OpenRound, signer: usize) -> Result<Held, RoundError> {
    let turn = round
        .standing
        .unwritten
        .ok_or_else(|| RoundError::new(Situation::NoTurnsLeft, "no quedan reservas en la ronda"))?;
    let base = sha256_of(&round.standing.latest);
    let reservation = Reservation::taken(signer, base, round.read_at)?;
    let written = serde_json::to_vec(&reservation)
        .map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))?;
    desk.write(round, &round.invitation.turns[turn].reservation, &written)?;
    Ok(Held { turn, reservation })
}

fn a_random_pause() -> Result<Duration, RoundError> {
    let random = getrandom::u64()
        .map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))?;
    Ok(Duration::from_millis(RETRY_FROM + random % RETRY_SPREAD))
}
