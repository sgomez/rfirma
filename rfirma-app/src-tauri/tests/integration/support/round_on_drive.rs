//! Una ronda creada en el Drive falso y lo que hacen en ella sus invitados: reservar, firmar y dejar lo que no se entiende.

use std::sync::Arc;

use rfirma_lib::rounds::domain::access::AccessToken;
use rfirma_lib::rounds::domain::error::RoundError;
use rfirma_lib::rounds::domain::invitation::{Invitation, Turn};
use rfirma_lib::rounds::domain::key::RoundLink;
use rfirma_lib::rounds::domain::pasted::link_in;
use rfirma_lib::rounds::domain::reservation::Reservation;
use rfirma_lib::rounds::domain::round::NewRound;
use rfirma_lib::rounds::domain::version::sha256_of;
use rfirma_lib::rounds::ports::DriveAccess;
use rfirma_lib::rounds::{OpenRounds, RoundsRoot};

use super::fake_drive::{Behaviour, FakeDrive, GOOGLE_DATE, TOKEN};
pub use super::round_memory;
use round_memory::nothing_remembered;

pub const DOCUMENT: &str = "Contrato de alquiler.pdf";
pub const GUESTS: [&str; 2] = ["Ana Ruiz", "Luis Peña"];

struct SignedIn;

impl DriveAccess for SignedIn {
    fn access_token(&self) -> Result<AccessToken, RoundError> {
        Ok(AccessToken::new(TOKEN))
    }
}

/// La raíz de `rounds` de un equipo con sesión de Google en ese Drive.
pub fn rounds_on(drive: &FakeDrive) -> RoundsRoot {
    RoundsRoot {
        access: Arc::new(SignedIn),
        drive: drive.service(),
        opened: OpenRounds::default(),
        remembered: nothing_remembered(),
    }
}

/// Una ronda en marcha.
pub struct RoundOnDrive {
    pub drive: FakeDrive,
    pub link: String,
}

impl RoundOnDrive {
    /// La de ese PDF, que ya firmó `organizer`.
    pub fn of(pdf: &[u8], organizer: &str) -> Self {
        Self::with_guests(pdf, organizer, &GUESTS)
    }

    /// La de ese PDF, que ya firmó `organizer`, con esos invitados.
    pub fn with_guests(pdf: &[u8], organizer: &str, guests: &[&str]) -> Self {
        Self::created(pdf, Some(organizer), guests)
    }

    /// La de ese PDF, que quien organiza no firma, con esos invitados.
    pub fn without_the_organizer(pdf: &[u8], guests: &[&str]) -> Self {
        Self::created(pdf, None, guests)
    }

    fn created(pdf: &[u8], organizer: Option<&str>, guests: &[&str]) -> Self {
        let drive = FakeDrive::that(Behaviour::Ordinary);
        let guests: Vec<_> = guests.iter().copied().map(str::to_owned).collect();
        let round = NewRound::of(pdf, DOCUMENT, organizer, &guests).expect("cabe");
        let created = rounds_on(&drive)
            .create(&round, &|_| {})
            .expect("la ronda se crea");
        let link = created.link.to_string();
        Self { drive, link }
    }

    /// Lo que dice su invitación.
    pub fn invitation(&self) -> Invitation {
        let link = self.parsed();
        let written = link
            .key
            .decrypt(&self.drive.content_of(&link.invitation))
            .expect("la clave la abre");
        serde_json::from_slice(&written).expect("es JSON")
    }

    /// Cambia la invitación por otra que ha escrito quien tiene la clave.
    pub fn replace_the_invitation(&self, content: &[u8]) {
        let id = self.parsed().invitation;
        self.drive.write(&id, self.encrypted(content));
    }

    /// El turno, contado desde cero.
    pub fn turn(&self, turn: usize) -> Turn {
        self.invitation().turns[turn].clone()
    }

    /// Reserva sobre esa versión a esa distancia de la hora de Google.
    pub fn reserve(&self, turn: usize, signer: usize, base: &[u8], seconds_ago: i64) {
        let reservation = Reservation {
            signer,
            base: sha256_of(base),
            at: GOOGLE_DATE.saturating_add_signed(-seconds_ago),
            nonce: format!("{turn}"),
        };
        let written = serde_json::to_vec(&reservation).expect("se escribe");
        self.write(&self.turn(turn).reservation.id, &written);
    }

    /// Sube algo cifrado al fichero de firma del turno.
    pub fn upload(&self, turn: usize, content: &[u8]) {
        self.write(&self.turn(turn).signature.id, content);
    }

    /// Escribe cifrado en un fichero.
    pub fn write(&self, file: &str, content: &[u8]) {
        self.drive.write(file, self.encrypted(content));
    }

    fn encrypted(&self, content: &[u8]) -> Vec<u8> {
        self.parsed().key.encrypt(content).expect("se cifra")
    }

    fn parsed(&self) -> RoundLink {
        link_in(&self.link).expect("es un enlace")
    }
}
