//! Crear una ronda: la carpeta, los ficheros de trabajo, el original cifrado y la invitación; si algo falla, no hay enlace y se borra lo creado.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::lock;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::invitation::{Invitation, Turn, WorkFile, FORMAT_VERSION};
use crate::rounds::domain::key::{RoundKey, RoundLink};
use crate::rounds::domain::round::{
    CreatedRound, NewRound, Progress, EMPTY_FILE, LIFETIME_SECONDS, RESERVATION_SECONDS,
};
use crate::rounds::domain::version::sha256_of;
use crate::rounds::ports::{CreatedFolder, LinkReader, OrganizerDrive};

/// Los nombres van sin cifrar: no dicen nada del documento ni de las personas.
const FOLDER_NAME: &str = "rFirma · firma conjunta";
const ORIGINAL_NAME: &str = "original";
const INVITATION_NAME: &str = "invitacion";

/// Cuántos ficheros de trabajo se crean a la vez.
const AT_ONCE: usize = 6;

/// Crea la ronda en el Drive de quien organiza y devuelve su enlace, contando el avance.
pub fn create(
    drive: &dyn OrganizerDrive,
    reader: &dyn LinkReader,
    round: &NewRound<'_>,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<CreatedRound, RoundError> {
    let creation = Creation {
        drive,
        round,
        key: RoundKey::generated()?,
        folder: drive.create_folder(FOLDER_NAME)?,
        steps: Steps::of(round, progress),
    };
    creation
        .filled(reader)
        .map_err(|error| match drive.delete(&creation.folder.id) {
            Ok(()) => error,
            Err(_) => error.adding("la carpeta sigue en Drive"),
        })
}

struct Creation<'a> {
    drive: &'a dyn OrganizerDrive,
    round: &'a NewRound<'a>,
    key: RoundKey,
    folder: CreatedFolder,
    steps: Steps<'a>,
}

impl Creation<'_> {
    fn filled(&self, reader: &dyn LinkReader) -> Result<CreatedRound, RoundError> {
        let first = self.readable_by_link(reader)?;
        let turns = self.turns(first)?;
        let original = self.original()?;
        let invitation = self.invitation(original, turns)?;
        Ok(CreatedRound {
            link: RoundLink {
                invitation,
                key: self.key.clone(),
            },
            expires_at: self.folder.at + LIFETIME_SECONDS,
        })
    }

    /// El primer fichero de trabajo, vacío, con el que se comprueba que la cuenta deja leer por enlace.
    fn readable_by_link(&self, reader: &dyn LinkReader) -> Result<String, RoundError> {
        let forbidden = |error: RoundError| match error.situation() {
            Situation::Refused => error.told_as(Situation::LinkSharingForbidden),
            _ => error,
        };
        self.drive
            .share_by_link(&self.folder.id)
            .map_err(forbidden)?;
        let file = self.empty_file(0)?;
        if reader.read(&file, EMPTY_FILE.len()).map_err(forbidden)? != EMPTY_FILE {
            return Err(RoundError::new(
                Situation::LinkSharingForbidden,
                "sin cuenta se lee otra cosa",
            ));
        }
        Ok(file)
    }

    fn empty_file(&self, position: usize) -> Result<String, RoundError> {
        let kind = ["reserva", "firma"][position % 2];
        let name = format!("{kind}-{}", position / 2 + 1);
        self.drive.create_file(&self.folder.id, &name, EMPTY_FILE)
    }

    /// Las parejas de reserva y firma, creadas de varias en varias; el primer fallo para a las demás.
    fn turns(&self, first: String) -> Result<Vec<Turn>, RoundError> {
        let how_many = self.round.turns() * 2;
        let next = AtomicUsize::new(0);
        let broken = AtomicBool::new(false);
        let work = || -> Result<Vec<(usize, WorkFile)>, RoundError> {
            let mut made = Vec::new();
            while !broken.load(Ordering::SeqCst) {
                let position = next.fetch_add(1, Ordering::SeqCst);
                if position >= how_many {
                    break;
                }
                let file = self
                    .work_file(position, &first)
                    .inspect_err(|_| broken.store(true, Ordering::SeqCst))?;
                made.push((position, file));
            }
            Ok(made)
        };
        let made = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(work)).collect();
            workers
                .into_iter()
                .map(|worker| {
                    worker
                        .join()
                        .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
                })
                .collect::<Result<Vec<_>, _>>()
        })?;
        Ok(paired(made.into_iter().flatten().collect()))
    }

    fn work_file(&self, position: usize, first: &str) -> Result<WorkFile, RoundError> {
        let id = match position {
            0 => first.to_owned(),
            _ => self.empty_file(position)?,
        };
        let upload_url = self.drive.upload_url(&id)?;
        self.steps.one_more();
        Ok(WorkFile { id, upload_url })
    }

    fn original(&self) -> Result<String, RoundError> {
        let encrypted = self.key.encrypt(self.round.pdf())?;
        let file = self
            .drive
            .create_large_file(&self.folder.id, ORIGINAL_NAME, &encrypted)?;
        self.steps.one_more();
        Ok(file)
    }

    fn invitation(&self, original: String, turns: Vec<Turn>) -> Result<String, RoundError> {
        let invitation = Invitation {
            version: FORMAT_VERSION,
            document_name: self.round.document_name().to_owned(),
            sha256: sha256_of(self.round.pdf()),
            original,
            signers: self.round.signers().to_vec(),
            organizer: self.round.organizer(),
            created_at: self.folder.at,
            reservation_seconds: RESERVATION_SECONDS,
            turns,
        };
        let written = serde_json::to_vec(&invitation)
            .map_err(|error| RoundError::new(Situation::Unexpected, error.to_string()))?;
        let encrypted = self.key.encrypt(&written)?;
        let file = self
            .drive
            .create_file(&self.folder.id, INVITATION_NAME, &encrypted)?;
        self.steps.one_more();
        Ok(file)
    }
}

fn paired(mut files: Vec<(usize, WorkFile)>) -> Vec<Turn> {
    files.sort_by_key(|(position, _)| *position);
    let mut files = files.into_iter().map(|(_, file)| file);
    std::iter::from_fn(|| {
        Some(Turn {
            reservation: files.next()?,
            signature: files.next()?,
        })
    })
    .collect()
}

/// La cuenta de los ficheros puestos en Drive, que sale en orden aunque los pongan varios hilos.
struct Steps<'a> {
    done: Mutex<usize>,
    total: usize,
    tell: &'a (dyn Fn(Progress) + Sync),
}

impl<'a> Steps<'a> {
    fn of(round: &NewRound<'_>, tell: &'a (dyn Fn(Progress) + Sync)) -> Self {
        let total = round.turns() * 2 + 2;
        tell(Progress { done: 0, total });
        Self {
            done: Mutex::new(0),
            total,
            tell,
        }
    }

    fn one_more(&self) {
        let mut done = lock(&self.done);
        *done += 1;
        (self.tell)(Progress {
            done: *done,
            total: self.total,
        });
    }
}
