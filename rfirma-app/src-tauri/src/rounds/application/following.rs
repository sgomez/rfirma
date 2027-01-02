//! Cómo van las rondas recordadas: se consultan todas, sin que haya dos consultas a la vez, y se cuenta cómo ha ido con cada una y lo que ha cambiado; lo que no contesta se queda como estaba.

use std::sync::{Arc, Mutex, OnceLock};

use crate::lock;
use crate::rounds::application::opening::{as_gone, open, OpenRound};
use crate::rounds::application::remembering::{not_saved, Remembered};
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::invitation::{WorkFile, LARGEST_INVITATION};
use crate::rounds::domain::key::RoundLink;
use crate::rounds::domain::remembered::{LastKnown, RememberedRound};
use crate::rounds::domain::reservation::LARGEST_RESERVATION;
use crate::rounds::domain::round::ENCRYPTION_OVERHEAD;
use crate::rounds::ports::{LinkReader, VersionReader, WorkFileState};

/// Alguien ha firmado en una ronda que organiza la persona.
#[derive(Clone, PartialEq, Eq)]
pub struct SomeoneSigned {
    /// La huella de la ronda.
    pub id: String,
    /// El nombre del documento.
    pub document_name: String,
    /// Quién ha firmado.
    pub name: String,
}

/// A una ronda recordada le faltaban firmas y ya no le falta ninguna.
#[derive(Clone, PartialEq, Eq)]
pub struct CompletedRound {
    /// La huella de la ronda.
    pub id: String,
    /// El nombre del documento.
    pub document_name: String,
}

/// Lo que ha cambiado en una consulta.
#[derive(Clone)]
pub struct RoundNews {
    /// La lista, tal como queda.
    pub rounds: Vec<RememberedRound>,
    /// Las firmas nuevas en las rondas que organiza la persona y a las que aún les faltan.
    pub signed: Vec<SomeoneSigned>,
    /// Las rondas recién completadas, las organice quien las organice.
    pub completed: Vec<CompletedRound>,
}

/// Cómo ha ido la consulta de una ronda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    /// Se sabe cómo va, con novedades o sin ellas.
    Checked,
    /// Drive no contesta.
    Offline,
    /// No se ha podido por otra causa.
    Failed,
}

impl From<&RoundError> for CheckOutcome {
    fn from(error: &RoundError) -> Self {
        match error.situation() {
            Situation::Unreachable => Self::Offline,
            _ => Self::Failed,
        }
    }
}

/// Una ronda consultada.
pub struct CheckedRound {
    /// La huella de la ronda.
    pub id: String,
    /// Cómo ha ido.
    pub outcome: CheckOutcome,
}

/// Lo que sale de una consulta.
pub struct RoundsCheck {
    /// Cómo ha ido con cada ronda.
    pub rounds: Vec<CheckedRound>,
    /// Lo que ha cambiado, si ha cambiado algo.
    pub news: Option<RoundNews>,
}

/// Lo que se cuenta mientras se consulta.
pub enum CheckMoment<'a> {
    /// Empieza.
    Started,
    /// Ha terminado.
    Finished(&'a RoundsCheck),
}

/// La consulta en marcha, que comparten todos los que la piden a la vez.
#[derive(Default)]
pub struct CheckInProgress(Mutex<Arc<OnceLock<Arc<RoundsCheck>>>>);

impl CheckInProgress {
    /// Lo que salga de la consulta en marcha o, si no la hay, de `check`.
    pub fn join(&self, check: impl FnOnce() -> RoundsCheck) -> Arc<RoundsCheck> {
        let joined = lock(&self.0).clone();
        let result = joined.get_or_init(|| Arc::new(check())).clone();
        let mut current = lock(&self.0);
        if Arc::ptr_eq(&current, &joined) {
            *current = Arc::default();
        }
        result
    }

    /// Cuántos comparten la consulta en marcha.
    #[cfg(test)]
    pub fn joined(&self) -> usize {
        Arc::strong_count(&lock(&self.0)) - 1
    }
}

/// Dónde mirar para saber si una ronda ya leída ha cambiado, sin volver a descargar el documento.
pub enum Checkpoint {
    /// Nadie va a firmar ya: solo puede dejar de compartirse.
    Finished,
    /// Quien vaya a firmar tiene que escribir antes en este fichero, mientras no caduque.
    NextReservation {
        reservation: WorkFile,
        expires_at: u64,
    },
    /// Alguien tiene una firma por subir.
    AwaitingASignature,
}

impl Checkpoint {
    fn of(round: &OpenRound) -> Self {
        if round.has_expired() || round.pending().is_empty() {
            return Self::Finished;
        }
        if round.standing.awaits_a_signature {
            return Self::AwaitingASignature;
        }
        match round.standing.unwritten {
            Some(turn) => Self::NextReservation {
                reservation: round.invitation.turns[turn].reservation.clone(),
                expires_at: round.invitation.expires_at(),
            },
            None => Self::Finished,
        }
    }

    fn still_holds(&self, reader: &dyn LinkReader) -> Result<bool, RoundError> {
        match self {
            Self::Finished => Ok(true),
            Self::AwaitingASignature => Ok(false),
            Self::NextReservation { expires_at, .. } if reader.google_time() >= *expires_at => {
                Ok(false)
            }
            Self::NextReservation { reservation, .. } => {
                let at_most = LARGEST_RESERVATION + ENCRYPTION_OVERHEAD;
                Ok(reader.work_file(reservation, at_most)? == WorkFileState::Free)
            }
        }
    }
}

/// Con qué se lee una ronda.
pub struct Reading<'a> {
    /// El Drive, sin cuenta.
    pub reader: &'a dyn LinkReader,
    /// Quién juzga las versiones.
    pub versions: &'a dyn VersionReader,
    /// De dónde son las URL de subida.
    pub upload_origin: &'a str,
}

impl Reading<'_> {
    /// La ronda leída entera, o nada si sigue como en `checkpoint`.
    fn since(
        &self,
        link: RoundLink,
        checkpoint: Option<&Checkpoint>,
    ) -> Result<Option<OpenRound>, RoundError> {
        if let Some(checkpoint) = checkpoint {
            let at_most = LARGEST_INVITATION + ENCRYPTION_OVERHEAD;
            self.reader
                .read(&link.invitation, at_most)
                .map_err(as_gone)?;
            if checkpoint.still_holds(self.reader)? {
                return Ok(None);
            }
        }
        open(self.reader, self.versions, self.upload_origin, link).map(Some)
    }
}

/// Lo que ha cambiado en una ronda.
enum Change {
    /// Ya no le falta ninguna firma.
    Completed(CompletedRound),
    /// Cualquier otra cosa, con quién ha firmado si la organiza la persona.
    Progress(Vec<SomeoneSigned>),
}

impl Remembered {
    /// Consulta todas las rondas y cuenta cómo ha ido con cada una y lo que ha cambiado.
    pub fn check(&self, reading: &Reading<'_>) -> RoundsCheck {
        let mut has_changed = false;
        let mut signed = Vec::new();
        let mut completed = Vec::new();
        let mut rounds = Vec::new();
        for known in self.memory.rounds().rounds {
            let outcome = match self.check_one(reading, &known) {
                Ok(Some(change)) => {
                    has_changed = true;
                    match change {
                        Change::Completed(round) => completed.push(round),
                        Change::Progress(signers) => signed.extend(signers),
                    }
                    CheckOutcome::Checked
                }
                Ok(None) => CheckOutcome::Checked,
                Err(error) => CheckOutcome::from(&error),
            };
            rounds.push(CheckedRound {
                id: known.id,
                outcome,
            });
        }
        let news = has_changed.then(|| RoundNews {
            rounds: self.list(),
            signed,
            completed,
        });
        RoundsCheck { rounds, news }
    }

    /// La consulta que no ha podido ni empezar, por ese fallo.
    pub fn unchecked(&self, error: &RoundError) -> RoundsCheck {
        let rounds = self.memory.rounds().rounds.into_iter();
        RoundsCheck {
            rounds: rounds
                .map(|known| CheckedRound {
                    id: known.id,
                    outcome: error.into(),
                })
                .collect(),
            news: None,
        }
    }

    /// Consulta esa ronda, la apunta y dice qué ha cambiado, si ha cambiado algo.
    fn check_one(
        &self,
        reading: &Reading<'_>,
        known: &RememberedRound,
    ) -> Result<Option<Change>, RoundError> {
        let (now, round) = self.last_known_now(reading, known)?;
        if !self.is_noted(known, &now)? {
            return Ok(None);
        }
        let change = round.map(|round| {
            let change = change_since(known, &now, &round);
            lock(&self.checkpoints).insert(known.id.clone(), Checkpoint::of(&round));
            change
        });
        Ok((now != known.last).then(|| change.unwrap_or(Change::Progress(Vec::new()))))
    }

    /// Cómo va ahora esa ronda, con lo leído si ha hecho falta leerla.
    fn last_known_now(
        &self,
        reading: &Reading<'_>,
        known: &RememberedRound,
    ) -> Result<(LastKnown, Option<OpenRound>), RoundError> {
        let link = self.link_without_insisting(&known.id)?;
        let invitation = link.invitation.clone();
        let has_finished = known.last.expired || known.missing() == 0;
        let checkpoint = lock(&self.checkpoints)
            .remove(&known.id)
            .or_else(|| has_finished.then_some(Checkpoint::Finished));
        let read = reading.since(link, checkpoint.as_ref());
        if let (Ok(None) | Err(_), Some(checkpoint)) = (&read, checkpoint) {
            lock(&self.checkpoints).insert(known.id.clone(), checkpoint);
        }
        match read {
            Ok(Some(round)) => Ok((round.last_known(), Some(round))),
            Ok(None) => Ok((still(known, true), None)),
            Err(error) if error.situation() == Situation::LinkGone => {
                if is_no_longer_shared(known, reading.reader, &invitation)? {
                    Ok((still(known, false), None))
                } else {
                    Err(error)
                }
            }
            Err(error) => Err(error),
        }
    }

    /// Apunta lo que ha cambiado, si nadie ha abierto ni quitado la ronda mientras se consultaba.
    fn is_noted(&self, known: &RememberedRound, now: &LastKnown) -> Result<bool, RoundError> {
        if *now == known.last {
            return Ok(true);
        }
        let mut was_there = false;
        let written = self.memory.update(&mut |rounds| {
            if let Some(round) = rounds
                .find(&known.id)
                .filter(|round| round.last == known.last)
            {
                round.last = now.clone();
                round.news = true;
                was_there = true;
            }
        });
        written.map_err(|_| not_saved())?;
        Ok(was_there)
    }
}

/// Si una ronda que no se abre ha dejado de compartirse; la que organiza la persona, solo si ya no está en Drive.
pub(super) fn is_no_longer_shared(
    known: &RememberedRound,
    reader: &dyn LinkReader,
    invitation: &str,
) -> Result<bool, RoundError> {
    Ok(!known.is_organized_here() || reader.is_deleted(invitation)?)
}

fn still(known: &RememberedRound, shared: bool) -> LastKnown {
    LastKnown {
        shared,
        ..known.last.clone()
    }
}

fn change_since(known: &RememberedRound, now: &LastKnown, round: &OpenRound) -> Change {
    if known.missing() > 0 && now.signed.len() >= known.signers {
        return Change::Completed(CompletedRound {
            id: known.id.clone(),
            document_name: known.document_name.clone(),
        });
    }
    Change::Progress(who_signed_since(known, now, round))
}

fn who_signed_since(
    known: &RememberedRound,
    now: &LastKnown,
    round: &OpenRound,
) -> Vec<SomeoneSigned> {
    if !known.is_organized_here() {
        return Vec::new();
    }
    now.signed
        .iter()
        .filter(|signer| !known.last.signed.contains(signer))
        .map(|signer| SomeoneSigned {
            id: known.id.clone(),
            document_name: known.document_name.clone(),
            name: round.invitation.signers[*signer].clone(),
        })
        .collect()
}

/// Consulta ya y después de cada espera, hasta que `wait` diga que no hay más.
pub fn keep_checking(check: impl Fn(), wait: impl Fn() -> bool) {
    loop {
        check();
        if !wait() {
            return;
        }
    }
}
