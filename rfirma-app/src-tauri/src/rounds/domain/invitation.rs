//! La invitación: el JSON cifrado con lo necesario para firmar en una ronda; no lleva la clave ni ningún correo.

use serde::{Deserialize, Serialize};

/// La versión del formato que escribe este rFirma.
pub const FORMAT_VERSION: u32 = 1;

/// Lo que dice la invitación de una ronda.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    /// La versión del formato.
    pub version: u32,
    /// El nombre del documento.
    pub document_name: String,
    /// El SHA-256 del original sin cifrar, en hexadecimal.
    pub sha256: String,
    /// El identificador en Drive del original cifrado.
    pub original: String,
    /// Los nombres de quienes firman.
    pub signers: Vec<String>,
    /// La posición en `signers` de quien organiza.
    pub organizer: usize,
    /// Cuándo se creó, en segundos desde 1970 según Google.
    pub created_at: u64,
    /// Cuánto dura una reserva, en segundos.
    pub reservation_seconds: u64,
    /// Las parejas de reserva y firma, en el orden en que se gastan.
    pub turns: Vec<Turn>,
}

/// Una pareja de ficheros de un solo uso.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    /// Donde se escribe la reserva.
    pub reservation: WorkFile,
    /// Donde se escribe la firma.
    pub signature: WorkFile,
}

/// Un fichero que se escribe una vez y sin cuenta.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkFile {
    /// Su identificador en Drive, con el que se lee.
    pub id: String,
    /// La URL de subida reanudable con la que se escribe.
    pub upload_url: String,
}
