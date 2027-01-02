//! Un equipo que recuerda sus rondas y lo que hacen en ellas las pruebas de recordarlas y de consultarlas.

use std::path::{Path, PathBuf};

use rfirma_lib::rounds::adapters::drive::DriveService;
use rfirma_lib::rounds::application::following::{CompletedRound, RoundNews};
use rfirma_lib::rounds::domain::remembered::RememberedRound;
use rfirma_lib::rounds::domain::round::NewRound;
use rfirma_lib::rounds::RoundsRoot;
use tempfile::TempDir;

use super::fake_drive::{Behaviour, FakeDrive};
use super::round_memory::{remembered_in, FakeKeyring};
use super::round_on_drive::{rounds_on, RoundOnDrive, DOCUMENT, GUESTS};
use super::versions_by_hand::{signed_over, ByHand};

pub const ORGANIZER: &str = "GIL LOPEZ MARTA";
pub const ANA: usize = 1;
pub const LUIS: usize = 2;

/// Un equipo: su carpeta personal y su llavero, que sobreviven a cerrar rFirma.
pub struct Machine {
    pub home: TempDir,
    pub keyring: FakeKeyring,
}

impl Machine {
    pub fn new() -> Self {
        Self {
            home: tempfile::tempdir().expect("hay directorio temporal"),
            keyring: FakeKeyring::default(),
        }
    }

    /// rFirma recién abierto en este equipo.
    pub fn started(&self, drive: &FakeDrive) -> RoundsRoot {
        RoundsRoot {
            remembered: remembered_in(self.home.path(), &self.keyring),
            ..rounds_on(drive)
        }
    }

    /// Lo que se lee en su carpeta personal, fichero a fichero.
    pub fn everything_on_disk(&self) -> Vec<(PathBuf, String)> {
        files_under(self.home.path())
    }
}

fn files_under(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("la carpeta existe") {
        let path = entry.expect("se lee").path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            let bytes = std::fs::read(&path).expect("se lee");
            found.push((path, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    found
}

pub fn the_original() -> Vec<u8> {
    signed_over(b"%PDF-1.7 el contrato\n", "2026-03-10T08", ORGANIZER)
}

pub fn a_round() -> RoundOnDrive {
    RoundOnDrive::of(&the_original(), ORGANIZER)
}

/// La ronda que organiza este equipo.
pub fn organized_on(machine: &Machine) -> RoundOnDrive {
    let drive = FakeDrive::that(Behaviour::Ordinary);
    let guests = GUESTS.map(str::to_owned);
    let pdf = the_original();
    let round = NewRound::of(&pdf, DOCUMENT, Some(ORGANIZER), &guests).expect("cabe");
    let created = machine
        .started(&drive)
        .create(&round, &|_| {})
        .expect("la ronda se crea");
    let link = created.link.to_string();
    RoundOnDrive { drive, link }
}

/// Firma en ese turno sobre esa versión y devuelve la nueva.
pub fn signs(round: &RoundOnDrive, turn: usize, signer: usize, base: &[u8]) -> Vec<u8> {
    let version = signed_over(base, &format!("2026-03-1{turn}T09"), GUESTS[signer - 1]);
    round.reserve(turn, signer, base, 5);
    round.upload(turn, &version);
    version
}

pub fn open(rounds: &RoundsRoot, round: &RoundOnDrive) -> String {
    match rounds.open(&round.link, &ByHand) {
        Ok((id, _)) => id,
        Err(error) => panic!("se abre: {error}"),
    }
}

pub fn only_one(rounds: &RoundsRoot) -> RememberedRound {
    let mut listed = rounds.remembered.list();
    assert_eq!(listed.len(), 1);
    listed.remove(0)
}

pub fn nobody_answers() -> DriveService {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("hay puerto");
    let gone = listener.local_addr().expect("tiene direccion");
    let mut service = a_round().drive.service();
    service.api = format!("http://{gone}");
    service.download = format!("http://{gone}/uc");
    service
}

/// Lo que ha cambiado al consultar las rondas, si ha cambiado algo.
pub fn check(rounds: &RoundsRoot) -> Option<RoundNews> {
    rounds.check(&ByHand, &|_| {}).news.clone()
}

/// Quién ha firmado y los documentos recién completados, de una sola consulta.
pub fn told(rounds: &RoundsRoot) -> (Vec<String>, Vec<CompletedRound>) {
    let news = check(rounds).expect("ha cambiado");
    (who_signed(Some(news.clone())), news.completed)
}

pub fn who_signed(news: Option<RoundNews>) -> Vec<String> {
    news.expect("ha cambiado")
        .signed
        .into_iter()
        .map(|signed| signed.name)
        .collect()
}
