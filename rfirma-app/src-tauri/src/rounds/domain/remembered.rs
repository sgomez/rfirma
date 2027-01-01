//! Lo que un equipo recuerda de una ronda suya: el documento, quién es la persona y el último estado sabido; ni el enlace ni los nombres de los demás (ADR-0010).

use std::fmt;

use serde::{Deserialize, Serialize};

/// Una ronda que se organiza o en la que se participa.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedRound {
    /// La huella de su enlace, con la que se nombra en la ventana y en el llavero.
    pub id: String,
    /// El nombre del documento.
    pub document_name: String,
    /// Cuántas personas firman.
    pub signers: usize,
    /// La posición de quien organiza entre los firmantes, si firma.
    pub organizer: Option<usize>,
    /// Si se creó en este equipo; en las apuntadas antes de saberse, no lo dice.
    #[serde(default)]
    pub created_here: bool,
    /// La posición de la persona, si se sabe.
    pub person: Option<usize>,
    /// Hasta cuándo sirve, en segundos desde 1970.
    pub expires_at: u64,
    /// Cómo iba la última vez que se supo.
    pub last: LastKnown,
    /// Si ha cambiado desde la última vez que se abrió.
    pub news: bool,
}

/// El último estado sabido de una ronda.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastKnown {
    /// Las posiciones de quienes han firmado, en orden.
    pub signed: Vec<usize>,
    /// Si ya no se podía firmar.
    pub expired: bool,
    /// Si su enlace abría algo.
    pub shared: bool,
}

/// Cómo se cuenta una ronda en la lista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundStatus {
    /// Falta la firma de la persona, o puede que falte, porque no se sabe quién es.
    AwaitsThePerson,
    /// Faltan las de otras.
    AwaitsOthers,
    /// Han firmado todas.
    SignedByAll,
    /// Ya no se puede firmar.
    Expired,
    /// El enlace ya no abre nada.
    NoLongerShared,
}

impl RememberedRound {
    /// Si la organiza la persona.
    pub fn is_organized_here(&self) -> bool {
        self.created_here || (self.person.is_some() && self.person == self.organizer)
    }

    /// Si la organiza la persona y no la firma.
    pub fn is_organized_without_signing(&self) -> bool {
        self.created_here && self.organizer.is_none()
    }

    /// Si se puede quitar de la lista: las propias, solo cuando ya no se comparten.
    pub fn can_be_forgotten(&self) -> bool {
        !self.is_organized_here() || self.status() == RoundStatus::NoLongerShared
    }

    /// Cuántas firmas faltan.
    pub fn missing(&self) -> usize {
        self.signers.saturating_sub(self.last.signed.len())
    }

    /// Cómo va.
    pub fn status(&self) -> RoundStatus {
        let has_signed = self
            .person
            .is_some_and(|person| self.last.signed.contains(&person));
        if !self.last.shared {
            RoundStatus::NoLongerShared
        } else if self.missing() == 0 {
            RoundStatus::SignedByAll
        } else if self.last.expired {
            RoundStatus::Expired
        } else if has_signed || self.is_organized_without_signing() {
            RoundStatus::AwaitsOthers
        } else {
            RoundStatus::AwaitsThePerson
        }
    }
}

/// Las rondas recordadas, de la más nueva a la más vieja; su `Debug` no las enseña.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RememberedRounds {
    /// Cada ronda, una sola vez.
    pub rounds: Vec<RememberedRound>,
}

impl RememberedRounds {
    /// La ronda con esa huella.
    pub fn find(&mut self, id: &str) -> Option<&mut RememberedRound> {
        self.rounds.iter_mut().find(|round| round.id == id)
    }

    /// Las rondas como salen en la lista: primero, las que esperan la firma de la persona.
    pub fn listed(mut self) -> Vec<RememberedRound> {
        self.rounds
            .sort_by_key(|round| round.status() != RoundStatus::AwaitsThePerson);
        self.rounds
    }
}

impl fmt::Debug for RememberedRounds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RememberedRounds(…)")
    }
}
