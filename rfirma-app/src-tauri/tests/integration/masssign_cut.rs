//! `masssign` cortado a medias: Ctrl-C al binario de verdad y la tarjeta falsa retirada entre documentos; solo Unix, por las señales y la tarjeta falsa.

use crate::support::command_line::*;
use crate::support::schema;
use crate::support::secret_pipe::rfirma_with_the_secret_on_descriptor_3;

use std::ffi::CString;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, ChildStderr, Stdio};

use fake_pkcs11::FakeCard;
use rfirma_lib::desktop::application::command_line::INTERRUPTED;

const DOCUMENTS: usize = 30;

struct Folder {
    _home: tempfile::TempDir,
    home: PathBuf,
    folder: PathBuf,
}

fn a_folder_with_pdfs(count: usize) -> Folder {
    let home = tempfile::tempdir().expect("deberia poder crearse un directorio temporal");
    let folder = home.path().join("contratos");
    std::fs::create_dir(&folder).expect("la carpeta deberia crearse");
    for number in 0..count {
        std::fs::write(folder.join(format!("{number:02}.pdf")), a_one_page_pdf())
            .expect("el PDF deberia escribirse");
    }
    Folder {
        home: home.path().to_path_buf(),
        _home: home,
        folder,
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("la carpeta deberia leerse")
        .map(|entry| {
            entry
                .expect("la entrada deberia leerse")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// El binario firmando la carpeta en el token de pruebas, con el PIN por el descriptor 3.
fn masssign_running_over(folder: &Folder) -> Child {
    let mut rfirma = rfirma_with_the_secret_on_descriptor_3(KIT_PASSWORD);
    rfirma.arg("masssign");
    for number in 0..DOCUMENTS {
        rfirma
            .arg("-i")
            .arg(folder.folder.join(format!("{number:02}.pdf")));
    }
    rfirma
        .args(["-alias", CARD_ACTIVE])
        .args(["-store", &format!("pkcs11:{}", the_card_module().display())])
        .args(["-password-fd", "3", "-json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("HOME", &folder.home)
        .env("XDG_CONFIG_HOME", folder.home.join("config"))
        .env("XDG_STATE_HOME", folder.home.join("state"))
        .env("XDG_DATA_HOME", folder.home.join("data"));
    rfirma.spawn().expect("el binario rfirma deberia lanzarse")
}

struct Cut {
    status: std::process::ExitStatus,
    stdout: Vec<u8>,
    stderr: String,
}

/// Espera a que el hijo atienda el SIGINT pendiente, porque dos pendientes a la vez se funden en uno.
fn attended_by(pid: i32) {
    let status = PathBuf::from(format!("/proc/{pid}/status"));
    let sigint = 1u64 << (libc::SIGINT - 1);
    for _ in 0..2000 {
        let Ok(text) = std::fs::read_to_string(&status) else {
            std::thread::sleep(std::time::Duration::from_millis(200));
            return;
        };
        let pending = text
            .lines()
            .find_map(|line| line.strip_prefix("ShdPnd:"))
            .and_then(|mask| u64::from_str_radix(mask.trim(), 16).ok())
            .unwrap_or(0);
        if pending & sigint == 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

struct Telling {
    stderr: BufReader<ChildStderr>,
    told: String,
}

/// Espera a que salga la primera línea con contador.
fn told_until_the_first_document(child: &mut Child) -> Telling {
    let mut stderr = BufReader::new(child.stderr.take().expect("stderr entubado"));
    let mut told = String::new();
    loop {
        let mut line = String::new();
        let read = stderr.read_line(&mut line).expect("stderr deberia leerse");
        told.push_str(&line);
        assert!(read > 0, "salió sin firmar ningún documento: {told}");
        if line.starts_with("[1/") {
            return Telling { stderr, told };
        }
    }
}

fn interrupt(child: &Child) {
    let pid = i32::try_from(child.id()).expect("un pid cabe en un i32");
    // SAFETY: kill solo manda una señal al hijo que se acaba de lanzar.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGINT) }, 0);
    attended_by(pid);
}

fn ended(mut child: Child, mut telling: Telling) -> Cut {
    telling
        .stderr
        .read_to_string(&mut telling.told)
        .expect("stderr deberia leerse");
    let mut stdout = Vec::new();
    child
        .stdout
        .take()
        .expect("stdout entubado")
        .read_to_end(&mut stdout)
        .expect("stdout deberia leerse");
    let status = child.wait().expect("el binario deberia terminar");
    Cut {
        status,
        stdout,
        stderr: telling.told,
    }
}

fn a_fifo_instead_of(path: &Path) {
    std::fs::remove_file(path).expect("el PDF deberia borrarse");
    let name = CString::new(path.as_os_str().as_bytes()).expect("una ruta sin nulos");
    // SAFETY: mkfifo solo lee la ruta, que vive hasta que vuelve.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_ctrl_c_stops_masssign_between_documents_with_130_and_the_pending_cancelled() {
    let folder = a_folder_with_pdfs(DOCUMENTS);

    let mut child = masssign_running_over(&folder);
    let telling = told_until_the_first_document(&mut child);
    interrupt(&child);
    let cut = ended(child, telling);

    assert_eq!(cut.status.code(), Some(INTERRUPTED), "{}", cut.stderr);
    let result = schema::conforming_json("masssign", &cut.stdout);
    let documents = result["documents"].as_array().expect("una lista");
    assert_eq!(documents.len(), DOCUMENTS);
    let signed: Vec<&str> = documents
        .iter()
        .filter_map(|document| document["output"].as_str())
        .collect();
    assert!(!signed.is_empty(), "{result}");
    assert_eq!(
        documents.last().expect("hay documentos")["failure"],
        "cancelled"
    );
    let mut left = names_in(&folder.folder);
    left.retain(|name| !(name.len() == "00.pdf".len() && name.ends_with(".pdf")));
    assert!(
        left.iter().all(|name| name.ends_with("-firmado.pdf")),
        "ningún temporal: {left:?}"
    );
    assert_eq!(left.len(), signed.len(), "ningún firmado de más: {left:?}");
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_second_ctrl_c_kills_masssign_on_the_spot() {
    let folder = a_folder_with_pdfs(DOCUMENTS);

    let second = folder.folder.join("01.pdf");
    a_fifo_instead_of(&second);

    let mut child = masssign_running_over(&folder);
    let fed = second.clone();
    let preparation = std::thread::spawn(move || std::fs::write(fed, a_one_page_pdf()));
    let telling = told_until_the_first_document(&mut child);
    preparation
        .join()
        .expect("el hilo deberia acabar")
        .expect("el PDF deberia entrar en el FIFO");
    // Abrir el FIFO espera a que el hijo lea el segundo documento, y tenerlo abierto lo deja ahí.
    let _held = OpenOptions::new()
        .write(true)
        .open(&second)
        .expect("el FIFO deberia abrirse");
    interrupt(&child);
    interrupt(&child);
    let cut = ended(child, telling);

    assert_eq!(cut.status.signal(), Some(libc::SIGINT), "{}", cut.stderr);
    assert!(cut.stdout.is_empty());
}

/// La terminal de guion que retira la tarjeta falsa en cuanto termina el primer documento.
struct RemovingTerminal<'a> {
    inner: ScriptedTerminal,
    card: &'a FakeCard,
}

impl Terminal for RemovingTerminal<'_> {
    fn is_interactive(&self) -> bool {
        self.inner.is_interactive()
    }

    fn secret(&self, asked: &AskedSecret<'_>) -> Result<ProtectedSecret, String> {
        self.inner.secret(asked)
    }

    fn chosen(&self, offered: &[OfferedCertificate], preselected: usize) -> Result<usize, String> {
        self.inner.chosen(offered, preselected)
    }

    fn report(&self, line: &str) {
        if line.starts_with("[1/") {
            self.card.take_out().expect("la tarjeta deberia retirarse");
        }
        self.inner.report(line);
    }
}

#[test]
#[ignore = "grada C: necesita librfirma_crypto.so (just test-native)"]
fn a_card_taken_out_between_documents_stops_the_batch_with_3_and_the_pending_unsigned() {
    let card = FakeCard::new().expect("la tarjeta falsa deberia montarse");
    let folder = a_folder_with_pdfs(3);
    let mut roots = the_roots_under(&folder.home);
    roots.identity.stores = vec![Store::module(card.module())];
    let terminal = RemovingTerminal {
        inner: ScriptedTerminal::typing(&[FakeCard::PIN]),
        card: &card,
    };
    let stores = SeenStores::over(roots.identity.all_stores());
    let signer = RootsSigner::of(&roots);
    let ports = CommandLinePorts {
        stores: &stores,
        terminal: &terminal,
        descriptor: &ProcessDescriptors,
        desktop: &NoWindow,
        filter: &NativeFilter,
        files: &DiskFiles,
        verifier: &NativeVerifier,
        reader: &EngineReading::over(&NativeEngine),
        time_zone: &SystemTimeZone,
        language: rfirma_lib::signing::domain::Language::Spanish,
        platform: rfirma_lib::desktop::adapters::paths::Platform::Linux,
        signer: &signer,
        window: &NoSiteWindow,
        sha1_allowed: false,
    };
    let mut arguments = vec!["masssign".to_owned()];
    for number in 0..3 {
        arguments.push("-i".to_owned());
        arguments.push(
            folder
                .folder
                .join(format!("{number:02}.pdf"))
                .to_string_lossy()
                .into_owned(),
        );
    }
    arguments.extend(["-alias", "CertFirmaDigital", "-json"].map(str::to_owned));

    let outcome = attend(&arguments, &ports);

    assert_eq!(outcome.exit_code, PARTIALLY_SIGNED, "{:?}", outcome.stderr);
    let result = schema::conforming_json("masssign", &outcome.stdout);
    assert!(result["documents"][0]["output"].is_string(), "{result}");
    assert_eq!(result["documents"][1]["failure"], "tokenAbsent", "{result}");
    assert_eq!(result["documents"][2]["failure"], "tokenAbsent", "{result}");
    assert_eq!(
        names_in(&folder.folder),
        vec!["00-firmado.pdf", "00.pdf", "01.pdf", "02.pdf"]
    );
}
