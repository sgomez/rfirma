//! Pruebas del certificado pegajoso: en la seleccion, la firma y `signandsave`.

use super::support::*;
use super::support_requests::*;
use crate::documents::application::documents::OpenedDocuments;
use crate::identity::application::tests::{a_certificate, a_usable_certificate, listed_from};
use crate::identity::domain::certificate::{ListedCertificate, TokenCertificate};
use crate::identity::ports::CertificateMemory;
use crate::signing::application::tests::a_memory;
use crate::site::application::errand::*;

#[test]
fn a_sticky_selection_opens_the_window_with_the_desk_remembered_row_preselected_and_answers_nothing(
) {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    memory
        .remember_the_certificate(ours[0].reference())
        .expect("la memoria de pruebas escribe");
    let live = a_live();
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);

    let engine = AnEngine::answering(&[&[0]]);
    let request = requested(&an_operation("&sticky=true"));
    let step = consent_for(
        &engine,
        &request,
        ours.clone(),
        &a_neighbourhood(home.path(), &listed, opened_for_nobody(), &memory),
        &live,
    );

    let ErrandStep::AskingForConsent {
        certificates: rows,
        sticky,
        ..
    } = step
    else {
        panic!("sin ventana no hay certificado: {step:?}");
    };
    assert!(sticky);
    assert!(
        rows[0].remembered,
        "la fila recordada llega preseleccionada"
    );
    assert_eq!(
        what_the_site_received(&mut wire),
        None,
        "la sede no recibe nada hasta que la persona consiente"
    );
}

#[test]
fn a_sticky_selection_sticks_the_chosen_one_to_its_session_and_not_to_the_desk() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA"), a_usable_certificate("OTRO")];
    let (listed, _) = listed_from(&ours);
    memory
        .remember_the_certificate(ours[0].reference())
        .expect("la memoria de pruebas escribe");
    let live = a_live();

    let engine = AnEngine::answering(&[&[0, 1], &[0], &[0, 1]]);
    let request = requested(&an_operation("&sticky=true"));
    let neighbours = a_neighbourhood(home.path(), &listed, opened_for_nobody(), &memory);
    let ErrandStep::AskingForConsent {
        certificates: rows,
        sticky,
        ..
    } = consent_for(&engine, &request, ours.clone(), &neighbours, &live)
    else {
        panic!("'sticky' pregunta siempre");
    };

    let reply = identity_handed_over(
        &engine,
        request.filter(),
        sticky,
        &ours,
        Choice::of(&rows[1].id),
        &neighbours,
        &live,
    );
    assert!(matches!(reply, SiteOutcome::Certificate(_)));
    assert!(
        memory
            .remembered_certificate()
            .is_some_and(|one| one.is_the_same_as(ours[0].reference())),
        "la sede no escribe en la memoria del escritorio"
    );

    let again = consent_for(&engine, &request, ours.clone(), &neighbours, &live);
    let ErrandStep::Answering(SiteOutcome::Certificate(der)) = again else {
        panic!("el fijado en la sesion contesta sin preguntar: {again:?}");
    };
    assert_eq!(
        der,
        ours[1].der(),
        "el fijado en la sesion manda sobre el recordado del escritorio"
    );
}

#[test]
fn two_site_sessions_do_not_share_the_sticky_certificate() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA"), a_usable_certificate("OTRO")];
    let (listed, _) = listed_from(&ours);
    let first = a_live();
    let second = a_live();

    let engine = AnEngine::answering(&[&[0, 1], &[0], &[0, 1]]);
    let request = requested(&an_operation("&sticky=true"));
    let neighbours = a_neighbourhood(home.path(), &listed, opened_for_nobody(), &memory);
    let ErrandStep::AskingForConsent {
        certificates: rows,
        sticky,
        ..
    } = consent_for(&engine, &request, ours.clone(), &neighbours, &first)
    else {
        panic!("'sticky' pregunta siempre");
    };
    identity_handed_over(
        &engine,
        request.filter(),
        sticky,
        &ours,
        Choice::of(&rows[1].id),
        &neighbours,
        &first,
    );
    assert!(
        first.the_stuck().is_some(),
        "la primera sesion fijo el suyo"
    );

    let ErrandStep::AskingForConsent {
        certificates: elsewhere,
        ..
    } = consent_for(&engine, &request, ours.clone(), &neighbours, &second)
    else {
        panic!("'sticky' pregunta siempre");
    };
    assert!(
        elsewhere.iter().all(|row| !row.stuck),
        "otra sesion no ve el certificado que fijo la primera"
    );
    assert_eq!(second.the_stuck(), None);
}

#[test]
fn resetsticky_forgets_the_session_one_and_leaves_the_desk_remembered_certificate_alone() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    memory
        .remember_the_certificate(ours[0].reference())
        .expect("la memoria de pruebas escribe");
    let live = a_live();
    live.stick(ours[0].reference());

    let engine = AnEngine::answering(&[&[0]]);
    let request = requested(&an_operation("&sticky=true&resetsticky=true"));
    let step = consent_for(
        &engine,
        &request,
        ours.clone(),
        &a_neighbourhood(home.path(), &listed, opened_for_nobody(), &memory),
        &live,
    );

    assert!(
        matches!(step, ErrandStep::AskingForConsent { .. }),
        "se pregunta: {step:?}"
    );
    assert_eq!(
        live.the_stuck(),
        None,
        "'resetsticky' olvida el de su sesion"
    );
    assert!(
        memory
            .remembered_certificate()
            .is_some_and(|one| one.is_the_same_as(ours[0].reference())),
        "el ultimo certificado usado del escritorio sigue donde estaba"
    );
}

#[test]
fn without_sticky_the_remembered_certificate_changes_nothing() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    memory
        .remember_the_certificate(ours[0].reference())
        .expect("la memoria de pruebas escribe");
    let live = a_live();

    let engine = AnEngine::answering(&[&[0]]);
    let request = requested(&an_operation(""));
    let neighbours = a_neighbourhood(home.path(), &listed, opened_for_nobody(), &memory);
    let step = consent_for(&engine, &request, ours.clone(), &neighbours, &live);

    let ErrandStep::AskingForConsent {
        certificates: rows,
        sticky,
        ..
    } = step
    else {
        panic!("sin 'sticky' se pregunta siempre");
    };
    assert!(!sticky, "sin 'sticky' no hay nada que recordar");
    assert!(
        memory.remembered_certificate().is_some(),
        "el recordado sigue donde estaba"
    );

    let reply = identity_handed_over(
        &AnEngine::answering(&[&[0]]),
        request.filter(),
        sticky,
        &ours,
        Choice::of(&rows[0].id),
        &neighbours,
        &live,
    );
    assert!(matches!(reply, SiteOutcome::Certificate(_)));
    assert_eq!(live.the_stuck(), None, "sin 'sticky' no se fija nada");
}

#[test]
fn a_sticky_sign_after_a_stuck_certificate_signs_with_it_without_asking() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA"), a_usable_certificate("OTRO")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    live.stick(ours[0].reference());
    let (handle, mut wire) = the_wire();
    live.answer_through(handle);

    let engine = AnEngine::answering(&[&[0, 1]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let request = signature_requested(&a_signature("sign", "&sticky=true"));
    let step = consent_to_sign(
        &a_desk(
            &engine,
            &policies,
            &a_neighbourhood(home.path(), &listed, &opened, &memory),
            &scratch,
        ),
        &request,
        ours.clone(),
        &live,
    );

    let ErrandStep::AskingToSign(consent) = step else {
        panic!("hay certificados que la sede acepta: {step:?}");
    };
    assert!(
        consent.certificates[0].stuck,
        "la fila fijada en la sesion llega preseleccionada"
    );
    assert!(!consent.certificates[1].stuck);
    assert_eq!(
        consent.already_chosen.as_deref(),
        Some(consent.certificates[0].id.as_str())
    );
    assert!(consent.without_asking, "el fijado firma sin preguntar");
    assert_eq!(
        what_the_site_received(&mut wire),
        None,
        "la sede no recibe nada hasta que la firma sale"
    );
}

#[test]
fn a_sticky_sign_and_save_after_a_stuck_certificate_signs_with_it_without_asking() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA"), a_usable_certificate("OTRO")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    live.stick(ours[0].reference());

    let engine = AnEngine::answering(&[&[0, 1]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let request = sign_and_save_requested(&a_sign_and_save("&sticky=true"));
    let step = consent_to_sign_and_save(
        &a_desk(
            &engine,
            &policies,
            &a_neighbourhood(home.path(), &listed, &opened, &memory),
            &scratch,
        ),
        &request,
        ours.clone(),
        &live,
    );

    let ErrandStep::AskingToSign(consent) = step else {
        panic!("hay certificados que la sede acepta: {step:?}");
    };
    assert!(
        consent.certificates[0].stuck,
        "la fila fijada en la sesion llega preseleccionada tambien en 'signandsave'"
    );
    assert!(consent.without_asking, "el fijado firma sin preguntar");
}

#[test]
fn a_sign_without_sticky_ignores_the_stuck_certificate() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA"), a_usable_certificate("OTRO")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    live.stick(ours[0].reference());

    let engine = AnEngine::answering(&[&[0, 1]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let request = signature_requested(&a_signature("sign", ""));
    let step = consent_to_sign(
        &a_desk(
            &engine,
            &policies,
            &a_neighbourhood(home.path(), &listed, &opened, &memory),
            &scratch,
        ),
        &request,
        ours.clone(),
        &live,
    );

    let ErrandStep::AskingToSign(consent) = step else {
        panic!("hay certificados que la sede acepta: {step:?}");
    };
    assert!(
        consent.certificates.iter().all(|row| !row.stuck),
        "sin 'sticky' en la firma no hay preseleccion por la sesion"
    );
    assert_eq!(consent.already_chosen, None);
}

#[test]
fn a_sticky_sign_whose_filter_excludes_the_stuck_certificate_opens_without_preselection() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA"), a_usable_certificate("OTRO")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    live.stick(ours[0].reference());

    let engine = AnEngine::answering(&[&[1]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let request = signature_requested(&a_signature("sign", "&sticky=true"));
    let step = consent_to_sign(
        &a_desk(
            &engine,
            &policies,
            &a_neighbourhood(home.path(), &listed, &opened, &memory),
            &scratch,
        ),
        &request,
        ours.clone(),
        &live,
    );

    let ErrandStep::AskingToSign(consent) = step else {
        panic!("hay un certificado que la sede acepta: {step:?}");
    };
    assert_eq!(
        consent.certificates.len(),
        1,
        "la ventana solo trae los que el filtro nuevo acepta"
    );
    assert!(
        !consent.certificates[0].stuck,
        "el filtro excluye al fijado, asi que no hay preseleccion"
    );
    assert_eq!(consent.already_chosen, None);
}

#[test]
fn resetsticky_on_a_sign_forgets_the_session_stuck_certificate() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    live.stick(ours[0].reference());

    let engine = AnEngine::answering(&[&[0]]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let request = signature_requested(&a_signature("sign", "&sticky=true&resetsticky=true"));
    let step = consent_to_sign(
        &a_desk(
            &engine,
            &policies,
            &a_neighbourhood(home.path(), &listed, &opened, &memory),
            &scratch,
        ),
        &request,
        ours.clone(),
        &live,
    );

    assert!(
        matches!(step, ErrandStep::AskingToSign(_)),
        "se pregunta: {step:?}"
    );
    assert_eq!(
        live.the_stuck(),
        None,
        "'resetsticky' en la firma olvida el de su sesion"
    );
}

fn rows_of_a_sticky_sign(ours: Vec<TokenCertificate>, stuck: usize) -> Vec<ListedCertificate> {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    live.stick(ours[stuck].reference());
    let every: Vec<usize> = (0..ours.len()).collect();
    let engine = AnEngine::answering(&[&every]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let request = signature_requested(&a_signature("sign", "&sticky=true"));
    let step = consent_to_sign(
        &a_desk(
            &engine,
            &policies,
            &a_neighbourhood(home.path(), &listed, &opened, &memory),
            &scratch,
        ),
        &request,
        ours.clone(),
        &live,
    );
    let ErrandStep::AskingToSign(consent) = step else {
        panic!("hay certificados que la sede acepta: {step:?}");
    };
    consent.certificates
}

#[test]
fn a_sticky_sign_stuck_on_the_second_copy_of_a_certificate_preselects_its_only_row() {
    let firma = a_usable_certificate("FIRMA");
    let ours = vec![firma.clone(), a_certificate("FIRMA-TARJETA", firma.der())];

    let rows = rows_of_a_sticky_sign(ours, 1);

    let preselected: Vec<bool> = rows.iter().map(|row| row.stuck).collect();
    assert_eq!(preselected, vec![true], "las dos copias son una sola fila");
}

#[test]
fn a_sticky_sign_after_a_certificate_with_two_copies_preselects_the_stuck_row() {
    let firma = a_usable_certificate("FIRMA");
    let ours = vec![
        firma.clone(),
        a_certificate("FIRMA-TARJETA", firma.der()),
        a_usable_certificate("OTRO"),
        a_usable_certificate("TERCERO"),
    ];

    let rows = rows_of_a_sticky_sign(ours, 2);

    let preselected: Vec<bool> = rows.iter().map(|row| row.stuck).collect();
    assert_eq!(
        preselected,
        vec![false, true, false],
        "la fila fijada es la de OTRO, no la que ocupa su posicion sin agrupar"
    );
}

#[test]
fn a_sticky_sign_consented_sticks_its_certificate_to_the_session() {
    let home = tempfile::tempdir().expect("deberia haber directorio temporal");
    let memory = a_memory(home.path());
    let ours = vec![a_usable_certificate("FIRMA")];
    let (listed, _) = listed_from(&ours);
    let opened = OpenedDocuments::new();
    let live = a_live();
    let engine = AnEngine::answering(&[&[0usize] as &[usize]; 4]);
    let policies = APolicyEngine::answering("");
    let scratch = home.path().join("errand");
    let mut neighbours = a_neighbourhood(home.path(), &listed, &opened, &memory);
    neighbours.ours = ours.clone();
    neighbours.bridge = TheBridge::answering();
    let desk = a_desk(&engine, &policies, &neighbours, &scratch);

    let url = a_signature("sign", "&sticky=true");
    let step = attend_operation(&desk, &url, decoded(&url), &live);
    let ErrandStep::AskingToSign(asked) = remembered(&live, step) else {
        panic!("hay certificados que la sede acepta");
    };
    consent(&desk, Choice::of(&asked.certificates[0].id), &live).expect("el certificado vale");

    assert!(
        live.the_stuck()
            .is_some_and(|stuck| stuck.is_the_same_as(ours[0].reference())),
        "la firma con 'sticky' fija el que firmo, como 'selectcert'"
    );
}
