//! Cómo van las rondas recordadas: se consultan todas cada cierto tiempo y se cuenta lo que ha cambiado; lo que no contesta se queda como estaba.

use crate::lock;
use crate::rounds::application::opening::{as_gone, open, OpenRound};
use crate::rounds::application::remembering::Remembered;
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

/// Lo que ha cambiado en una consulta.
pub struct RoundNews {
    /// La lista, tal como queda.
    pub rounds: Vec<RememberedRound>,
    /// Las firmas nuevas en las rondas que organiza la persona.
    pub signed: Vec<SomeoneSigned>,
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

impl Remembered {
    /// Consulta todas las rondas y cuenta lo que ha cambiado, si ha cambiado algo.
    pub fn check(&self, reading: &Reading<'_>) -> Option<RoundNews> {
        let mut has_changed = false;
        let mut signed = Vec::new();
        for known in self.memory.rounds().rounds {
            let Some((now, round)) = self.last_known_now(reading, &known) else {
                continue;
            };
            if !self.is_noted(&known, &now) {
                continue;
            }
            has_changed |= now != known.last;
            if let Some(round) = round {
                signed.extend(who_signed_since(&known, &now, &round));
                lock(&self.checkpoints).insert(known.id, Checkpoint::of(&round));
            }
        }
        has_changed.then(|| RoundNews {
            rounds: self.list(),
            signed,
        })
    }

    /// Cómo va ahora esa ronda, con lo leído si ha hecho falta leerla; nada, si no se puede saber.
    fn last_known_now(
        &self,
        reading: &Reading<'_>,
        known: &RememberedRound,
    ) -> Option<(LastKnown, Option<OpenRound>)> {
        let link = self.link_without_insisting(&known.id)?;
        let has_finished = known.last.expired || known.missing() == 0;
        let checkpoint = lock(&self.checkpoints)
            .remove(&known.id)
            .or_else(|| has_finished.then_some(Checkpoint::Finished));
        let read = reading.since(link, checkpoint.as_ref());
        if let (Ok(None) | Err(_), Some(checkpoint)) = (&read, checkpoint) {
            lock(&self.checkpoints).insert(known.id.clone(), checkpoint);
        }
        match read {
            Ok(Some(round)) => Some((round.last_known(), Some(round))),
            Ok(None) => Some((still(known, true), None)),
            Err(error) if error.situation() == Situation::LinkGone => {
                Some((still(known, false), None))
            }
            Err(_) => None,
        }
    }

    /// Apunta lo que ha cambiado, si nadie ha abierto ni quitado la ronda mientras se consultaba.
    fn is_noted(&self, known: &RememberedRound, now: &LastKnown) -> bool {
        if *now == known.last {
            return true;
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
        written.is_ok() && was_there
    }
}

fn still(known: &RememberedRound, shared: bool) -> LastKnown {
    LastKnown {
        shared,
        ..known.last.clone()
    }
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

/// Consulta ya y después de cada espera, hasta que `wait` diga que no hay más, y cuenta cada novedad.
pub fn keep_checking(
    check: impl Fn() -> Option<RoundNews>,
    wait: impl Fn() -> bool,
    tell: impl Fn(RoundNews),
) {
    loop {
        if let Some(news) = check() {
            tell(news);
        }
        if !wait() {
            return;
        }
    }
}
