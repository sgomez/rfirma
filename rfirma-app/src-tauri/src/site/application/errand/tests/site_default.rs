//! Pruebas del certificado por defecto en las sedes: qué fila llega señalada y qué se guarda al consentir.

use super::automatic_selection::{
    a_local_batch, a_remote_batch, a_selection, a_signature as a_declared_signature,
};
use super::support::*;
use super::support_requests::a_signature;
use crate::documents::application::documents::OpenedDocuments;
use crate::identity::adapters::dnie::dnie_store;
use crate::identity::application::tests::{
    a_certificate_with_id, a_usable_certificate, an_expired_certificate, listed_from,
};
use crate::identity::domain::certificate::{CertificateRef, ListedCertificate, TokenCertificate};
use crate::identity::domain::store::Store;
use crate::identity::ports::CertificateMemory as _;
use crate::signing::adapters::memory::Memory;
use crate::signing::application::configuration_memory::Configuration;
use crate::signing::application::tests::a_memory;
use crate::site::application::errand::*;
use crate::site::domain::protocol::AfirmaUrl;

/// Un certificado utilizable con su propio `CKA_ID`, que es por lo que se reencuentra el de por defecto.
fn usable(label: &str, cka_id: u8) -> TokenCertificate {
    a_certificate_with_id(label, cka_id, a_usable_certificate(label).der())
}

/// El certificado de firma de un DNIe leído con rdnie: todos comparten coordenadas y ninguno trae `CKA_ID`.
fn on_a_dnie() -> TokenCertificate {
    let reference = CertificateRef::new(dnie_store(), "DNIe", "CertFirmaDigital", None);
    TokenCertificate::new(reference, a_usable_certificate("FIRMA").der().to_vec())
}

/// Una persona con sus certificados y su memoria en disco, delante de una sede.
struct APerson {
    home: tempfile::TempDir,
    memory: Memory,
    ours: Vec<TokenCertificate>,
    live: LiveErrand,
}

impl APerson {
    fn with(ours: Vec<TokenCertificate>) -> Self {
        let home = tempfile::tempdir().expect("deberia haber directorio temporal");
        Self {
            memory: a_memory(home.path()),
            home,
            ours,
            live: a_live(),
        }
    }

    fn with_two() -> Self {
        Self::with(vec![usable("FIRMA", 1), usable("OTRO", 2)])
    }

    fn having_by_default(self, position: usize) -> Self {
        self.memory
            .remember_the_site_default(&self.ours[position])
            .expect("la memoria de pruebas escribe");
        self
    }

    /// Atiende la operación, de la que la sede acepta `accepted`, y deja actuar a la ventana con sus filas.
    fn before<T>(
        &self,
        url: &AfirmaUrl,
        accepted: &[usize],
        acts: impl FnOnce(&ErrandDesk<'_, AnEngine, APolicyEngine>, Vec<ListedCertificate>) -> T,
    ) -> T {
        let (listed, _) = listed_from(&self.ours);
        let opened = OpenedDocuments::new();
        let engine = AnEngine::answering(&[accepted, &[0], &[0], &[0]]);
        let policies = APolicyEngine::answering("");
        let scratch = self.home.path().join("errand");
        let mut neighbours = a_neighbourhood(self.home.path(), &listed, &opened, &self.memory);
        neighbours.ours = self.ours.clone();
        neighbours.bridge = TheBridge::answering();
        let desk = a_desk(&engine, &policies, &neighbours, &scratch);
        let step = attend_operation(&desk, url, decoded(url), &self.live);
        let rows = rows_of(&remembered(&self.live, step));
        acts(&desk, rows)
    }

    /// Las filas que llegan a la ventana.
    fn sees(&self, url: &AfirmaUrl, accepted: &[usize]) -> Vec<ListedCertificate> {
        self.before(url, accepted, |_, rows| rows)
    }

    /// Consiente con la fila dada y la casilla tal como la manda la ventana.
    fn consents(&self, url: &AfirmaUrl, row: usize, the_box: Option<bool>) {
        self.consents_among(url, &[0, 1], row, the_box);
    }

    fn consents_among(
        &self,
        url: &AfirmaUrl,
        accepted: &[usize],
        row: usize,
        the_box: Option<bool>,
    ) {
        self.before(url, accepted, |desk, rows| {
            consent(
                desk,
                Choice::of(&rows[row].id).with_the_box(the_box),
                &self.live,
            )
            .expect("el certificado sirve");
        });
    }

    /// La posición del certificado por defecto que ha quedado guardado, si ha quedado alguno.
    fn by_default(&self) -> Option<usize> {
        let saved = self.memory.site_default_certificate()?;
        self.ours.iter().position(|one| saved.matches(one))
    }
}

fn rows_of(step: &ErrandStep) -> Vec<ListedCertificate> {
    match step {
        ErrandStep::AskingForConsent { certificates, .. } => certificates.clone(),
        ErrandStep::AskingToSign(asked) => asked.certificates.clone(),
        other => rows_of_a_batch(other),
    }
}

fn rows_of_a_batch(step: &ErrandStep) -> Vec<ListedCertificate> {
    match step {
        ErrandStep::AskingToSignTheBatch(asked) => asked.certificates.clone(),
        ErrandStep::AskingToSignTheLocalBatch(asked) => asked.certificates.clone(),
        other => panic!("la operacion pide consentimiento: {other:?}"),
    }
}

fn marked(rows: &[ListedCertificate]) -> Vec<bool> {
    rows.iter().map(|row| row.site_default).collect()
}

/// Las cuatro operaciones que preguntan por un certificado.
fn every_operation() -> [(&'static str, AfirmaUrl); 4] {
    [
        ("selectcert", a_selection("")),
        ("sign", a_declared_signature("sign", "")),
        ("lote remoto", a_remote_batch("")),
        ("lote local", a_local_batch("")),
    ]
}

#[test]
fn the_row_of_the_site_default_arrives_marked_in_every_operation() {
    for (operation, url) in every_operation() {
        let person = APerson::with_two().having_by_default(1);

        let rows = person.sees(&url, &[0, 1]);

        assert_eq!(marked(&rows), [false, true], "{operation}");
    }
}

#[test]
fn a_site_default_the_site_rejects_marks_no_row() {
    let person = APerson::with_two().having_by_default(1);

    let rows = person.sees(&a_selection(""), &[0]);

    assert_eq!(marked(&rows), [false]);
}

#[test]
fn a_site_default_that_is_nowhere_marks_no_row_and_is_not_forgotten() {
    let person = APerson::with_two();
    let absent = usable("TARJETA", 9);
    person
        .memory
        .remember_the_site_default(&absent)
        .expect("la memoria de pruebas escribe");

    let rows = person.sees(&a_selection(""), &[0, 1]);

    assert_eq!(marked(&rows), [false, false]);
    assert!(person.memory.site_default_certificate().is_some());
}

#[test]
fn the_dnie_of_another_person_is_not_the_default_nor_clears_it() {
    let hers = on_a_dnie();
    let someone_elses = APerson::with(vec![on_a_dnie()]);
    someone_elses
        .memory
        .remember_the_site_default(&hers)
        .expect("la memoria de pruebas escribe");

    let rows = someone_elses.sees(&a_selection(""), &[0]);
    assert_eq!(marked(&rows), [false]);

    someone_elses.consents_among(&a_selection(""), &[0], 0, Some(false));
    let saved = someone_elses.memory.site_default_certificate();
    assert!(saved.is_some_and(|saved| saved.matches(&hers)));
}

#[test]
fn an_expired_site_default_arrives_marked_and_unusable() {
    let person = APerson::with(vec![
        usable("FIRMA", 1),
        a_certificate_with_id("CADUCADO", 2, an_expired_certificate("CADUCADO").der()),
    ])
    .having_by_default(1);

    let rows = person.sees(&a_selection(""), &[0, 1]);

    assert_eq!(marked(&rows), [false, true]);
    assert!(!rows[1].status.is_usable());
}

#[test]
fn the_stuck_the_default_and_the_last_used_are_told_apart() {
    let person = APerson::with(vec![
        usable("USADO", 1),
        usable("DEFECTO", 2),
        usable("FIJADO", 3),
    ])
    .having_by_default(1);
    person
        .memory
        .remember_the_certificate(person.ours[0].reference())
        .expect("la memoria de pruebas escribe");
    person.live.stick(person.ours[2].reference());

    let rows = person.sees(&a_signature("sign", "&sticky=true"), &[0, 1, 2]);

    let marks: Vec<_> = rows
        .iter()
        .map(|row| (row.remembered, row.site_default, row.stuck))
        .collect();
    assert_eq!(
        marks,
        [
            (true, false, false),
            (false, true, false),
            (false, false, true)
        ]
    );
}

#[test]
fn consenting_with_the_box_ticked_makes_it_the_site_default_even_over_another() {
    for (operation, url) in every_operation() {
        let person = APerson::with_two().having_by_default(0);

        person.consents(&url, 1, Some(true));

        assert_eq!(person.by_default(), Some(1), "{operation}");
    }
}

#[test]
fn consenting_with_the_default_and_the_box_cleared_removes_it() {
    for (operation, url) in every_operation() {
        let person = APerson::with_two().having_by_default(1);

        person.consents(&url, 1, Some(false));

        assert_eq!(
            person.memory.site_default_certificate(),
            None,
            "{operation}"
        );
    }
}

#[test]
fn clearing_the_box_removes_the_default_saved_from_another_copy_of_the_same_certificate() {
    let signature = usable("FIRMA", 1);
    let person = APerson::with(vec![
        signature.clone(),
        a_certificate_with_id("FIRMA-TARJETA", 2, signature.der()),
    ])
    .having_by_default(1);

    person.before(&a_selection(""), &[0, 1], |desk, rows| {
        assert_eq!(marked(&rows), [true], "las dos copias son una sola fila");
        consent(
            desk,
            Choice::of(&rows[0].id).with_the_box(Some(false)),
            &person.live,
        )
        .expect("el certificado sirve");
    });

    assert_eq!(person.memory.site_default_certificate(), None);
}

#[test]
fn clearing_the_box_of_a_row_that_arrived_unmarked_leaves_the_default_of_a_store_out_of_scope() {
    let in_the_browser = CertificateRef::new(
        Store::nss("/usr/lib/libsoftokn3.so", std::path::Path::new("/perfil")),
        "NSS Certificate DB",
        "FIRMA",
        vec![1],
    );
    let on_the_card = usable("FIRMA", 1);
    let person = APerson::with(vec![
        TokenCertificate::new(in_the_browser, on_the_card.der().to_vec()),
        on_the_card,
    ])
    .having_by_default(1);

    let only_the_browser = an_operation("&keystore=MOZ_UNI");
    person.before(&only_the_browser, &[0], |desk, rows| {
        assert_eq!(marked(&rows), [false]);
        consent(
            desk,
            Choice::of(&rows[0].id).with_the_box(Some(false)),
            &person.live,
        )
        .expect("el certificado sirve");
    });

    assert_eq!(person.by_default(), Some(1));
}

#[test]
fn consenting_with_another_and_the_box_cleared_leaves_the_default_alone() {
    for (operation, url) in every_operation() {
        let person = APerson::with_two().having_by_default(0);

        person.consents(&url, 1, Some(false));

        assert_eq!(person.by_default(), Some(0), "{operation}");
    }
}

#[test]
fn a_window_that_does_not_send_the_box_saves_nothing_whatever_the_site_declares() {
    let declared = "useByDefault=true\nsiteDefault=true\nsite_default_certificate=OTRO\n";
    for url in [
        a_selection(declared),
        a_declared_signature("sign", declared),
        a_remote_batch(declared),
        a_local_batch(declared),
    ] {
        let untouched = APerson::with_two().having_by_default(0);
        untouched.consents(&url, 1, None);
        assert_eq!(untouched.by_default(), Some(0));

        let unset = APerson::with_two();
        unset.consents(&url, 1, None);
        assert_eq!(unset.memory.site_default_certificate(), None);
    }
}

#[test]
fn declining_or_closing_the_window_saves_nothing() {
    let person = APerson::with_two().having_by_default(0);
    person.sees(&a_declared_signature("sign", ""), &[0, 1]);
    decline(&person.live);
    assert_eq!(person.by_default(), Some(0));

    person.sees(&a_declared_signature("sign", ""), &[0, 1]);
    answer_before_closing(&person.live);
    assert_eq!(person.by_default(), Some(0));
}

#[test]
fn a_window_that_consents_alone_saves_nothing_even_if_it_sends_the_box() {
    let person = APerson::with_two().having_by_default(0);
    person.live.stick(person.ours[1].reference());

    person.consents(&a_signature("sign", "&sticky=true"), 1, Some(true));

    assert_eq!(person.by_default(), Some(0));
}

#[test]
fn a_signature_refused_when_consenting_does_not_change_the_default() {
    let person = APerson::with_two();

    person.before(&a_selection(""), &[0, 1], |desk, _| {
        consent(
            desk,
            Choice::of("un-asa-que-no-existe").with_the_box(Some(true)),
            &person.live,
        )
        .expect_err("el asa no es de ningun certificado");
    });

    assert_eq!(person.memory.site_default_certificate(), None);
}

#[test]
fn a_site_default_waits_for_the_consent_like_any_other() {
    let person = APerson::with_two().having_by_default(0);
    person
        .memory
        .remember_configuration(&Configuration {
            honour_automatic_selection: true,
            ..Configuration::default()
        })
        .expect("la memoria de pruebas escribe");

    for url in [
        a_selection("headless=true\n"),
        a_declared_signature("sign", "headless=true\n"),
        a_remote_batch("headless=true\n"),
        a_signature("sign", "&sticky=true"),
    ] {
        person.before(&url, &[0, 1], |_, rows| {
            assert_eq!(marked(&rows), [true, false]);
        });
        assert!(
            !person.live.the_window_consents_alone(),
            "con dos candidatos se pregunta"
        );
    }
}

#[test]
fn the_site_writes_no_other_field_of_the_state() {
    let person = APerson::with_two();
    person
        .memory
        .remember_the_certificate(person.ours[0].reference())
        .expect("la memoria de pruebas escribe");

    person.consents(&a_declared_signature("sign", ""), 1, Some(true));

    let last_used = person.memory.remembered_certificate();
    assert_eq!(person.by_default(), Some(1));
    assert_eq!(last_used.as_ref(), Some(person.ours[0].reference()));
}
