//! Abrir una ronda desde su enlace: se descarga sin cuenta, se descifra, se valida y se sabe cómo va; no reserva ni firma nada.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::lock;
use crate::rounds::application::signing::Attempt;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::invitation::{Invitation, LARGEST_INVITATION};
use crate::rounds::domain::key::{RoundKey, RoundLink};
use crate::rounds::domain::remembered::LastKnown;
use crate::rounds::domain::reservation::{Reservation, LARGEST_RESERVATION};
use crate::rounds::domain::round::{ENCRYPTION_OVERHEAD, LARGEST_DOCUMENT, LARGEST_VERSION};
use crate::rounds::domain::settling::{settle, Signature, Standing, TurnState, Turns};
use crate::rounds::domain::version::sha256_of;
use crate::rounds::ports::{LinkReader, VersionReader, WorkFileState};
use crate::signing::domain::{DocumentSignature, DocumentSignatures};

/// Una ronda abierta, tal como estaba al leerla.
pub struct OpenRound {
    /// El enlace con el que se abrió.
    pub link: RoundLink,
    /// Lo que dice su invitación.
    pub invitation: Invitation,
    /// La versión que vale, quién ha firmado y quién está firmando.
    pub standing: Standing,
    /// Las firmas de la versión que vale.
    pub signatures: DocumentSignatures,
    /// Por cada firmante, dónde está su firma en `signatures`.
    pub signed_at: Vec<Option<usize>>,
    /// La hora de Google al leerla, en segundos desde 1970.
    pub read_at: u64,
}

impl OpenRound {
    /// Si ya no se puede firmar.
    pub fn has_expired(&self) -> bool {
        self.read_at >= self.invitation.expires_at()
    }

    /// Si la firma de esa persona cuenta; la de quien organiza firmando, desde el principio.
    pub fn has_signed(&self, signer: usize) -> bool {
        Some(signer) == self.invitation.organizer
            || self
                .standing
                .signed
                .iter()
                .any(|signed| signed.signer == signer)
    }

    /// Si el turno es de una persona que no es esa.
    pub fn is_someone_else_signing(&self, signer: usize) -> bool {
        let signing = self.standing.signing.as_ref();
        signing.is_some_and(|signing| signing.signer != signer)
    }

    /// Hasta cuándo tiene el turno quien está firmando, en segundos desde 1970.
    pub fn turn_ends_at(&self) -> Option<u64> {
        let signing = self.standing.signing.as_ref()?;
        Some(signing.ends_at(self.invitation.reservation_seconds))
    }

    /// Las posiciones de quienes faltan por firmar.
    pub fn pending(&self) -> Vec<usize> {
        (0..self.invitation.signers.len())
            .filter(|signer| !self.has_signed(*signer))
            .collect()
    }

    fn original(&self) -> &[u8] {
        &self.standing.latest[..self.standing.original_ends_at]
    }

    /// La versión que se subió en ese turno, si cuenta y va justo sobre `previous`.
    fn version_of(&self, turn: usize, previous: &[u8]) -> Option<&[u8]> {
        let mut base = self.original();
        for signed in &self.standing.signed {
            let version = &self.standing.latest[..signed.ends_at];
            if signed.turn == turn {
                return (base == previous).then_some(version);
            }
            base = version;
        }
        None
    }

    /// Lo que se recuerda de cómo va.
    pub fn last_known(&self) -> LastKnown {
        LastKnown {
            signed: (0..self.invitation.signers.len())
                .filter(|signer| self.has_signed(*signer))
                .collect(),
            expired: self.has_expired(),
            shared: true,
        }
    }
}

/// Las rondas abiertas en esta sesión, solo en memoria, cada una tras la huella de su enlace.
#[derive(Default)]
pub struct OpenRounds(Mutex<BTreeMap<String, Opened>>);

struct Opened {
    round: Arc<OpenRound>,
    attempt: Arc<Attempt>,
}

impl OpenRounds {
    /// Apunta la ronda, en lugar de como estuviera antes.
    pub fn note(&self, round: OpenRound) -> (String, Arc<OpenRound>) {
        let id = round.link.fingerprint();
        let round = Arc::new(round);
        lock(&self.0)
            .entry(id.clone())
            .and_modify(|open| open.round = Arc::clone(&round))
            .or_insert_with(|| Opened {
                round: Arc::clone(&round),
                attempt: Arc::default(),
            });
        (id, round)
    }

    /// Suelta la ronda, con su documento.
    pub fn close(&self, id: &str) {
        lock(&self.0).remove(id);
    }

    /// La ronda que hay tras el asa.
    pub fn get(&self, handle: &str) -> Result<Arc<OpenRound>, RoundError> {
        self.behind(handle, |open| Arc::clone(&open.round))
    }

    /// Lo que se está firmando en la ronda que hay tras el asa.
    pub fn attempt(&self, handle: &str) -> Result<Arc<Attempt>, RoundError> {
        self.behind(handle, |open| Arc::clone(&open.attempt))
    }

    fn behind<T>(&self, handle: &str, take: impl Fn(&Opened) -> T) -> Result<T, RoundError> {
        lock(&self.0).get(handle).map(take).ok_or_else(|| {
            RoundError::new(Situation::Unexpected, "no hay ninguna ronda tras esa asa")
        })
    }
}

/// Lee la ronda de ese enlace, con las URL de subida de ese origen.
pub fn open(
    reader: &dyn LinkReader,
    versions: &dyn VersionReader,
    upload_origin: &str,
    link: RoundLink,
) -> Result<OpenRound, RoundError> {
    open_from(None, reader, versions, upload_origin, link)
}

/// Como `open`, sin volver a descargar el original ni las versiones que ya cuentan en `known`.
pub fn open_from(
    known: Option<&OpenRound>,
    reader: &dyn LinkReader,
    versions: &dyn VersionReader,
    upload_origin: &str,
    link: RoundLink,
) -> Result<OpenRound, RoundError> {
    let invitation = Invitation::read(
        &opened(reader, &link.key, &link.invitation, LARGEST_INVITATION)?,
        upload_origin,
    )?;
    let known = known.filter(|known| known.invitation == invitation);
    let original = match known {
        Some(known) => known.original().to_vec(),
        None => downloaded_original(reader, &link.key, &invitation)?,
    };
    let turns = DriveTurns {
        known,
        reader,
        versions,
        invitation: &invitation,
        key: &link.key,
    };
    let standing = settle(
        original,
        invitation.turns.len(),
        invitation.reservation_seconds,
        &turns,
    )
    .map_err(as_gone)?;
    let (signatures, signed_at) = whose_signatures(versions, &invitation, &standing)?;
    Ok(OpenRound {
        link,
        invitation,
        standing,
        signatures,
        signed_at,
        read_at: reader.google_time(),
    })
}

fn downloaded_original(
    reader: &dyn LinkReader,
    key: &RoundKey,
    invitation: &Invitation,
) -> Result<Vec<u8>, RoundError> {
    let original = opened(reader, key, &invitation.original, LARGEST_DOCUMENT)?;
    if sha256_of(&original) != invitation.sha256 {
        return Err(gone("el original no es el de la invitacion"));
    }
    Ok(original)
}

/// El contenido descifrado de un fichero sin el que no hay ronda.
fn opened(
    reader: &dyn LinkReader,
    key: &RoundKey,
    file: &str,
    at_most: usize,
) -> Result<Vec<u8>, RoundError> {
    let encrypted = reader
        .read(file, at_most + ENCRYPTION_OVERHEAD)
        .map_err(as_gone)?;
    key.decrypt(&encrypted)
        .filter(|content| content.len() <= at_most)
        .ok_or_else(|| gone("la clave del enlace no lo abre"))
}

/// Drive contesta igual a un enlace equivocado y a una ronda cancelada.
pub(super) fn as_gone(error: RoundError) -> RoundError {
    match error.situation() {
        Situation::Refused | Situation::SessionNeeded => error.told_as(Situation::LinkGone),
        _ => error,
    }
}

fn gone(what: &str) -> RoundError {
    RoundError::new(Situation::LinkGone, what)
}

struct DriveTurns<'a> {
    known: Option<&'a OpenRound>,
    reader: &'a dyn LinkReader,
    versions: &'a dyn VersionReader,
    invitation: &'a Invitation,
    key: &'a RoundKey,
}

impl Turns for DriveTurns<'_> {
    fn reservation(&self, turn: usize) -> Result<TurnState, RoundError> {
        let file = &self.invitation.turns[turn].reservation;
        let at_most = LARGEST_RESERVATION + ENCRYPTION_OVERHEAD;
        Ok(match self.reader.work_file(file, at_most)? {
            WorkFileState::Free => TurnState::Free,
            WorkFileState::Burnt | WorkFileState::TooLarge => TurnState::Wasted,
            WorkFileState::Written(encrypted) => self
                .key
                .decrypt(&encrypted)
                .and_then(|written| Reservation::read(&written, self.invitation.signers.len()))
                .map_or(TurnState::Wasted, TurnState::Reserved),
        })
    }

    fn signature(&self, turn: usize, previous: &[u8]) -> Result<Signature, RoundError> {
        let known = self
            .known
            .and_then(|known| known.version_of(turn, previous));
        if let Some(version) = known {
            return Ok(Signature::Extends(version.to_vec()));
        }
        let file = &self.invitation.turns[turn].signature;
        let at_most = LARGEST_VERSION + ENCRYPTION_OVERHEAD;
        let encrypted = match self.reader.work_file(file, at_most)? {
            WorkFileState::Free | WorkFileState::Burnt => return Ok(Signature::Missing),
            WorkFileState::TooLarge => return Ok(Signature::Rejected),
            WorkFileState::Written(encrypted) => encrypted,
        };
        let version = self
            .key
            .decrypt(&encrypted)
            .filter(|version| version.len() <= LARGEST_VERSION)
            .filter(|version| version.len() > previous.len() && version.starts_with(previous));
        Ok(match version {
            Some(version) if self.versions.extends(previous, &version)? => {
                Signature::Extends(version)
            }
            _ => Signature::Rejected,
        })
    }

    fn now(&self) -> u64 {
        self.reader.google_time()
    }
}

/// Las firmas de la última versión y dónde está entre ellas la de cada firmante: la que añadió su versión.
fn whose_signatures(
    versions: &dyn VersionReader,
    invitation: &Invitation,
    standing: &Standing,
) -> Result<(DocumentSignatures, Vec<Option<usize>>), RoundError> {
    let mut before = versions.signatures(&standing.latest[..standing.original_ends_at])?;
    let mut added: Vec<_> = invitation
        .organizer
        .map(|organizer| {
            let own = before
                .signatures()
                .iter()
                .rfind(|signature| signature.name == invitation.signers[organizer]);
            (organizer, own.cloned())
        })
        .into_iter()
        .collect();
    for signed in &standing.signed {
        let after = versions.signatures(&standing.latest[..signed.ends_at])?;
        added.push((signed.signer, the_new_one(&before, &after).cloned()));
        before = after;
    }
    let latest = before;
    let mut signed_at = vec![None; invitation.signers.len()];
    for (signer, signature) in added {
        signed_at[signer] = signature.and_then(|signature| {
            latest
                .signatures()
                .iter()
                .position(|other| is_the_same(other, &signature))
        });
    }
    Ok((latest, signed_at))
}

/// Van ordenadas por la fecha que declaran, así que la nueva no es siempre la última.
fn the_new_one<'a>(
    before: &DocumentSignatures,
    after: &'a DocumentSignatures,
) -> Option<&'a DocumentSignature> {
    let mut old: Vec<&DocumentSignature> = before.signatures().iter().collect();
    after.signatures().iter().find(|signature| {
        match old.iter().position(|known| is_the_same(known, signature)) {
            Some(at) => {
                old.swap_remove(at);
                false
            }
            None => true,
        }
    })
}

/// La validez no se compara: puede cambiar al firmar otra persona encima.
fn is_the_same(one: &DocumentSignature, other: &DocumentSignature) -> bool {
    let identity = |signature: &DocumentSignature| {
        (
            signature.certificate_serial_number.clone(),
            signature.certificate_issuer.clone(),
            signature.signing_time.clone(),
        )
    };
    identity(one) == identity(other)
}
