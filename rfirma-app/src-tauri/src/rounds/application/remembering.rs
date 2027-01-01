//! Las rondas que recuerda este equipo: se apuntan al crearlas y al abrirlas, se listan, se sabe su enlace y se olvidan; sin llavero no se guarda ninguna (ADR-0010).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use crate::identity::domain::keyring::KeyringError;
use crate::lock;
use crate::rounds::application::deniable::KeyringRefusal;
use crate::rounds::application::following::{is_no_longer_shared, CheckInProgress, Checkpoint};
use crate::rounds::application::opening::OpenRound;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::key::RoundLink;
use crate::rounds::domain::remembered::{LastKnown, RememberedRound};
use crate::rounds::domain::round::{CreatedRound, NewRound};
use crate::rounds::ports::{LinkKeeper, LinkReader, RoundsMemory};

/// Las rondas de este equipo, entre el disco y el llavero, con lo que esta sesión ya sabe de ellas.
pub struct Remembered {
    pub(super) memory: Arc<dyn RoundsMemory + Send + Sync>,
    keeper: Arc<dyn LinkKeeper + Send + Sync>,
    /// Los enlaces ya leídos, para no volver al llavero en cada consulta.
    links: Mutex<BTreeMap<String, RoundLink>>,
    /// Las creadas en esta sesión, que sin llavero no se apuntan en ningún otro sitio.
    created: Mutex<BTreeSet<String>>,
    refusal: KeyringRefusal,
    pub(super) checkpoints: Mutex<BTreeMap<String, Checkpoint>>,
    pub(in crate::rounds) checking: CheckInProgress,
}

impl Remembered {
    /// Las que hay en esa memoria, con sus enlaces en ese llavero.
    pub fn of(
        memory: Arc<dyn RoundsMemory + Send + Sync>,
        keeper: Arc<dyn LinkKeeper + Send + Sync>,
    ) -> Self {
        Self {
            memory,
            keeper,
            links: Mutex::default(),
            created: Mutex::default(),
            refusal: KeyringRefusal::default(),
            checkpoints: Mutex::default(),
            checking: CheckInProgress::default(),
        }
    }

    /// Las mismas, compartiendo con la sesión la negativa al llavero.
    pub fn heeding(self, refusal: KeyringRefusal) -> Self {
        Self { refusal, ..self }
    }

    /// Las rondas como salen en la lista.
    pub fn list(&self) -> Vec<RememberedRound> {
        self.memory.rounds().listed()
    }

    /// Apunta la que se acaba de crear, que organiza la persona.
    pub fn created(&self, round: &NewRound<'_>, created: &CreatedRound) {
        lock(&self.created).insert(created.link.fingerprint());
        self.keep(
            &created.link,
            RememberedRound {
                id: created.link.fingerprint(),
                document_name: round.document_name().to_owned(),
                signers: round.signers().len(),
                organizer: round.organizer(),
                created_here: true,
                person: round.organizer(),
                expires_at: created.expires_at,
                last: LastKnown {
                    signed: round.organizer().into_iter().collect(),
                    expired: false,
                    shared: true,
                },
                news: false,
            },
        );
    }

    /// Apunta la que se acaba de abrir, si no estaba, y vuelve a guardar su enlace.
    pub fn opened(&self, round: &OpenRound) {
        let id = round.link.fingerprint();
        self.keep(
            &round.link,
            RememberedRound {
                created_here: self.was_created_here(&id),
                id,
                document_name: round.invitation.document_name.clone(),
                signers: round.invitation.signers.len(),
                organizer: round.invitation.organizer,
                person: None,
                expires_at: round.invitation.expires_at(),
                last: round.last_known(),
                news: false,
            },
        );
    }

    /// Pone al día la que se acaba de leer para la persona, que deja de ser novedad; si no estaba, no la apunta.
    pub fn is_as_read(&self, round: &OpenRound) {
        self.touch(&round.link.fingerprint(), |known| {
            known.last = round.last_known();
            known.news = false;
        });
    }

    /// Cambia una ronda recordada y la guarda, si con eso cambia algo.
    fn touch(&self, id: &str, change: impl Fn(&mut RememberedRound)) {
        let changes = self.memory.rounds().find(id).is_some_and(|known| {
            let before = known.clone();
            change(known);
            *known != before
        });
        if changes {
            let _ = self.memory.update(&mut |rounds| {
                if let Some(known) = rounds.find(id) {
                    change(known);
                }
            });
        }
    }

    /// El enlace va delante: una ronda sin él no se podría volver a abrir.
    fn keep(&self, link: &RoundLink, round: RememberedRound) {
        let id = round.id.clone();
        let was_there = self.memory.rounds().find(&id).is_some();
        let kept = self.keeper.keep(&id, link);
        self.refusal.heed(&kept);
        if kept.is_err() {
            if was_there {
                lock(&self.links).insert(id, link.clone());
            }
            return;
        }
        let mut new = Some(round);
        let written = was_there
            || self
                .memory
                .update(&mut |rounds| {
                    if rounds.find(&id).is_none() {
                        rounds.rounds.splice(0..0, new.take());
                    }
                })
                .is_ok();
        if !written {
            self.refusal.heed(&self.keeper.forget(&id));
            return;
        }
        lock(&self.links).insert(id, link.clone());
    }

    /// Apunta que el enlace ya no abre nada, si es que ha dejado de compartirse.
    pub fn is_gone(&self, id: &str, reader: &dyn LinkReader, invitation: &str) {
        let is_shared =
            self.memory.rounds().find(id).is_some_and(|known| {
                !is_no_longer_shared(known, reader, invitation).unwrap_or(false)
            });
        if is_shared {
            return;
        }
        self.touch(id, |known| {
            known.last.shared = false;
            known.news = false;
        });
    }

    /// Si la ronda se creó en este equipo, hasta donde se sabe.
    pub fn was_created_here(&self, id: &str) -> bool {
        lock(&self.created).contains(id)
            || self
                .memory
                .rounds()
                .find(id)
                .is_some_and(|known| known.created_here)
    }

    /// Quién dijo la persona que era en esa ronda.
    pub fn person_in(&self, id: &str) -> Option<usize> {
        self.memory.rounds().find(id)?.person
    }

    /// Apunta quién es la persona; quien la organiza no deja de hacerlo por elegir otro certificado.
    pub fn note_the_person(&self, id: &str, person: usize) {
        self.touch(id, |known| {
            if !known.is_organized_here() {
                known.person = Some(person);
            }
        });
    }

    /// El enlace de una ronda recordada.
    pub fn link_of(&self, id: &str) -> Result<RoundLink, RoundError> {
        if let Some(known) = lock(&self.links).get(id) {
            return Ok(known.clone());
        }
        let read = self.keeper.link(id);
        self.refusal.heed(&read);
        let link = read
            .map_err(closed)?
            .ok_or_else(|| RoundError::new(Situation::LinkLost, "el llavero no tiene el enlace"))?;
        lock(&self.links).insert(id.to_owned(), link.clone());
        Ok(link)
    }

    /// El enlace, sin insistir a quien ya ha negado el llavero.
    pub(super) fn link_without_insisting(&self, id: &str) -> Result<RoundLink, RoundError> {
        if self.refusal.stands() {
            let known = lock(&self.links).get(id).cloned();
            return known.ok_or_else(|| closed(KeyringError::AccessDenied));
        }
        self.link_of(id)
    }

    /// Lo que lleva el mensaje de una ronda que organiza la persona, para volver a darlo.
    pub fn to_share_again(&self, id: &str) -> Result<CreatedRound, RoundError> {
        match self.memory.rounds().find(id) {
            Some(known) if known.is_organized_here() => Ok(CreatedRound {
                link: self.link_of(id)?,
                expires_at: known.expires_at,
            }),
            _ => Err(RoundError::new(
                Situation::Unexpected,
                "la ronda no la organiza la persona",
            )),
        }
    }

    /// Olvida la ronda y su enlace, si se puede quitar de la lista.
    pub fn forget(&self, id: &str) -> Result<(), RoundError> {
        match self.memory.rounds().find(id) {
            Some(known) if !known.can_be_forgotten() => Err(RoundError::new(
                Situation::Unexpected,
                "la ronda la organiza la persona y se sigue compartiendo",
            )),
            _ => self.erase(id),
        }
    }

    /// Olvida la que se acaba de dejar de compartir; sin llavero puede que no se recordara.
    pub fn stopped_sharing(&self, id: &str) -> Result<(), RoundError> {
        if self.memory.rounds().find(id).is_none() {
            return Ok(());
        }
        self.erase(id)
    }

    /// El enlace va delante: si se quedara en el llavero, nadie sabría que está ahí.
    fn erase(&self, id: &str) -> Result<(), RoundError> {
        let forgotten = self.keeper.forget(id);
        self.refusal.heed(&forgotten);
        forgotten.map_err(closed)?;
        lock(&self.links).remove(id);
        lock(&self.checkpoints).remove(id);
        self.memory
            .update(&mut |rounds| rounds.rounds.retain(|round| round.id != id))
            .map_err(|_| not_saved())
    }
}

pub(super) fn not_saved() -> RoundError {
    RoundError::new(Situation::Unexpected, "no se ha podido guardar la lista")
}

pub(super) fn closed(error: KeyringError) -> RoundError {
    let situation = match error {
        KeyringError::AccessDenied => Situation::KeyringDenied,
        _ => Situation::KeyringClosed,
    };
    RoundError::new(situation, error.to_string())
}
