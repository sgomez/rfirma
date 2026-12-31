//! La ronda que se quiere crear, sus límites, el avance de la creación y lo que sale de ella.

use super::error::{RoundError, Situation};
use super::key::RoundLink;

/// Cuántas personas firman como mucho en una ronda, contando a quien organiza si firma.
pub const MOST_SIGNERS: usize = 10;

/// Lo más que ocupa un nombre, en caracteres.
pub const LONGEST_NAME: usize = 1000;

/// Lo que puede ocupar el PDF, porque Drive interpone una página al descargar sin cuenta uno grande.
pub const LARGEST_DOCUMENT: usize = 10 * 1024 * 1024;

/// Lo que puede ocupar una versión con sus firmas, en bytes.
pub const LARGEST_VERSION: usize = 2 * LARGEST_DOCUMENT;

/// Lo que `age` añade como mucho a lo que cifra, en bytes.
pub const ENCRYPTION_OVERHEAD: usize = 64 * 1024;

/// Las parejas de reserva y firma de cada invitado: una colisión puede gastar una sin guardar nada.
pub const TURNS_PER_GUEST: usize = 4;

/// Cuánto sirve una ronda, que es lo que duran las URL de subida de Google.
pub const LIFETIME_SECONDS: u64 = 7 * 24 * 60 * 60;

/// Cuánto dura una reserva.
pub const RESERVATION_SECONDS: u64 = 10 * 60;

/// Lo que tarda Drive en enseñar a todos lo mismo tras una escritura; antes, lo que se lee no cuenta.
pub const SETTLING_SECONDS: u64 = 10;

/// Lo que se escribe en el fichero de firma para soltar el turno, que no es una firma.
pub const RELEASED: &[u8] = b"cancelado";

/// Lo que lleva un fichero de trabajo sin usar, lo único sin cifrar.
pub const EMPTY_FILE: &[u8] = b"RFIRMA-EMPTY\n";

/// Una ronda por crear, ya dentro de los límites.
pub struct NewRound<'a> {
    pdf: &'a [u8],
    document_name: &'a str,
    organizer: Option<usize>,
    signers: Vec<String>,
}

impl<'a> NewRound<'a> {
    /// La ronda de ese PDF con quien organiza delante, si lo ha firmado; los nombres en blanco no cuentan y los larguísimos se recortan.
    pub fn of(
        pdf: &'a [u8],
        document_name: &'a str,
        organizer: Option<&str>,
        guests: &[String],
    ) -> Result<Self, RoundError> {
        let signers: Vec<String> = organizer
            .into_iter()
            .chain(guests.iter().map(|guest| guest.trim()))
            .filter(|name| !name.is_empty())
            .map(|name| name.chars().take(LONGEST_NAME).collect())
            .collect();
        let refused = |situation, detail: String| Err(RoundError::new(situation, detail));
        let organizer = organizer.map(|_| ORGANIZER);
        if to_sign(signers.len(), organizer) == 0 {
            return refused(Situation::NobodyInvited, "no hay ningun invitado".into());
        }
        if signers.len() > MOST_SIGNERS {
            return refused(
                Situation::TooManySigners,
                format!("{} firmantes", signers.len()),
            );
        }
        if pdf.len() > LARGEST_DOCUMENT {
            return refused(Situation::DocumentTooLarge, format!("{} bytes", pdf.len()));
        }
        Ok(Self {
            pdf,
            document_name,
            organizer,
            signers,
        })
    }

    /// El PDF que se comparte, tal cual.
    pub fn pdf(&self) -> &[u8] {
        self.pdf
    }

    /// El nombre del documento.
    pub fn document_name(&self) -> &str {
        self.document_name
    }

    /// La posición de quien organiza entre los firmantes, si firma.
    pub fn organizer(&self) -> Option<usize> {
        self.organizer
    }

    /// Todas las personas que firman.
    pub fn signers(&self) -> &[String] {
        &self.signers
    }

    /// Cuántas parejas de reserva y firma necesita.
    pub fn turns(&self) -> usize {
        turns_for(self.signers.len(), self.organizer)
    }
}

/// A cuántas personas les falta firmar al crear una ronda de tantos firmantes; si quien organiza firma, ya lo ha hecho.
pub fn to_sign(signers: usize, organizer: Option<usize>) -> usize {
    signers.saturating_sub(usize::from(organizer.is_some()))
}

/// Las parejas de reserva y firma de una ronda de tantos firmantes.
pub fn turns_for(signers: usize, organizer: Option<usize>) -> usize {
    to_sign(signers, organizer) * TURNS_PER_GUEST
}

/// La posición de quien organiza entre los firmantes, si firma.
const ORGANIZER: usize = 0;

/// Cuánto va hecho de la creación.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Los ficheros ya puestos en Drive.
    pub done: usize,
    /// Los que hacen falta.
    pub total: usize,
}

/// Lo que lleva el mensaje de una ronda, recién creada o no.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatedRound {
    /// El enlace, el mismo para todos.
    pub link: RoundLink,
    /// Hasta cuándo sirve, en segundos desde 1970.
    pub expires_at: u64,
}
