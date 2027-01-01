//! Dejar de compartir una ronda: se borra su carpeta con la cuenta de quien organiza, y una que ya no existe cuenta como borrada.

use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::key::RoundLink;
use crate::rounds::ports::{LinkReader, OrganizerDrive};

/// Borra del Drive la ronda de ese enlace.
pub fn cancel(
    drive: &dyn OrganizerDrive,
    reader: &dyn LinkReader,
    link: &RoundLink,
) -> Result<(), RoundError> {
    match drive.folder_of(&link.invitation)? {
        Some(folder) => drive.delete(&folder),
        None => nothing_behind_the_link(reader, link),
    }
}

/// Con `drive.file`, a otra cuenta o a otro cliente Drive le dice que no existe: lo confirma el enlace.
fn nothing_behind_the_link(reader: &dyn LinkReader, link: &RoundLink) -> Result<(), RoundError> {
    if reader.is_deleted(&link.invitation)? {
        return Ok(());
    }
    Err(RoundError::new(
        Situation::FolderOutOfReach,
        "la sesion de Google no alcanza una ronda que sigue en Drive",
    ))
}
