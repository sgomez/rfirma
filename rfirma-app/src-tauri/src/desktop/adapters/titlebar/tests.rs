use std::path::Path;

use super::super::views_titlebar::{TitlebarActionView, TitlebarRecentView, TitlebarRoundView};
use super::*;

#[test]
fn a_state_equal_to_the_last_applied_is_ignored() {
    assert_eq!(decide(Some(&1), &1, false), Arrival::Ignore);
    assert_eq!(decide(Some(&1), &1, true), Arrival::Ignore);
}

#[test]
fn a_different_state_without_an_open_menu_is_applied() {
    assert_eq!(decide(Some(&1), &2, false), Arrival::Apply);
    assert_eq!(decide(None, &1, false), Arrival::Apply);
}

#[test]
fn a_different_state_with_an_open_menu_is_deferred() {
    assert_eq!(decide(Some(&1), &2, true), Arrival::Defer);
}

#[test]
fn closing_the_menu_applies_only_the_last_deferred_state() {
    let mut pacing = Pacing::new();
    assert_eq!(pacing.arrive(1, false), Some(1));
    assert_eq!(pacing.arrive(2, true), None);
    assert_eq!(pacing.arrive(3, true), None);

    assert_eq!(pacing.menu_closed(), Some(3));
    assert_eq!(pacing.menu_closed(), None);
    assert_eq!(pacing.arrive(3, false), None);
}

#[test]
fn closing_the_menu_applies_nothing_when_the_last_arrival_matched_the_applied_state() {
    let mut pacing = Pacing::new();
    assert_eq!(pacing.arrive(1, false), Some(1));
    assert_eq!(pacing.arrive(2, true), None);
    assert_eq!(pacing.arrive(1, true), None);

    assert_eq!(pacing.menu_closed(), None);
}

#[test]
fn closing_the_menu_with_nothing_deferred_applies_nothing() {
    let mut pacing = Pacing::new();
    assert_eq!(pacing.arrive(1, false), Some(1));

    assert_eq!(pacing.menu_closed(), None);
}

fn recent(signed: bool, found: bool, location: Option<&str>) -> TitlebarRecentView {
    TitlebarRecentView {
        path: "opaque-id".into(),
        name: "informe.pdf".into(),
        location: location.map(Into::into),
        signed,
        found,
    }
}

#[test]
fn a_recent_without_location_still_arrives_and_leaves_the_second_line_empty() {
    let arrived: TitlebarRecentView = serde_json::from_value(serde_json::json!({
        "path": "opaque-id",
        "name": "informe.pdf",
        "folder": "Documentos",
        "signed": false,
        "found": true,
    }))
    .unwrap();

    assert_eq!(arrived.location, None);
    assert_eq!(second_line(&arrived, "No se encuentra"), "");
    assert_eq!(announcement(&arrived, "No se encuentra"), "informe.pdf");
}

#[test]
fn the_second_line_of_a_found_recent_is_its_location() {
    let found = recent(false, true, Some("~/Documentos"));
    assert_eq!(second_line(&found, "No se encuentra"), "~/Documentos");
}

#[test]
fn the_second_line_of_a_missing_recent_says_it_is_not_found() {
    let missing = recent(false, false, Some("~/Documentos"));
    assert_eq!(second_line(&missing, "No se encuentra"), "No se encuentra");
}

#[test]
fn a_row_announces_its_name_whether_it_is_signed_and_its_second_line() {
    let signed = recent(true, true, Some("~/Documentos"));
    assert_eq!(
        announcement(&signed, "No se encuentra"),
        "informe.pdf \u{2713}, ~/Documentos"
    );
    let missing = recent(false, false, None);
    assert_eq!(
        announcement(&missing, "No se encuentra"),
        "informe.pdf, No se encuentra"
    );
}

#[test]
fn the_tooltip_of_a_recent_is_its_absolute_path_with_home_expanded() {
    let inside = recent(false, true, Some("~/Documentos/2026"));
    assert_eq!(
        tooltip(&inside, Some(Path::new("/home/ana"))).as_deref(),
        Some("/home/ana/Documentos/2026/informe.pdf")
    );
    let at_home = recent(false, false, Some("~/"));
    assert_eq!(
        tooltip(&at_home, Some(Path::new("/home/ana"))).as_deref(),
        Some("/home/ana/informe.pdf")
    );
    let outside = recent(false, true, Some("/srv/actas"));
    assert_eq!(
        tooltip(&outside, Some(Path::new("/home/ana"))).as_deref(),
        Some("/srv/actas/informe.pdf")
    );
}

#[test]
fn a_recent_without_location_has_no_tooltip() {
    assert_eq!(
        tooltip(&recent(false, true, None), Some(Path::new("/home/ana"))),
        None
    );
}

fn state(open_entries: Option<serde_json::Value>) -> TitlebarStateView {
    let mut sent = serde_json::json!({
        "openVisible": true,
        "warningVisible": false,
        "labels": {
            "open": "Abrir PDF…", "openTooltip": "Ctrl+O", "warning": "w", "menu": "m",
            "status": "s", "preferences": "p", "feedback": "f", "about": "a",
            "recents": "r", "clearRecents": "c", "notFound": "n", "openMenu": "o",
            "massSigning": "Firmar varios documentos", "massSigningFolder": "Abrir carpeta…",
        },
        "recents": [],
    });
    if let Some(entries) = open_entries {
        sent["openEntries"] = entries;
    }
    serde_json::from_value(sent).unwrap()
}

fn open_entries(rounds: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "pdf": "PDF…", "folder": "Carpeta…", "link": "Enlace…",
        "roundsHeading": "Firmas conjuntas", "removeRound": "Quitar de la lista",
        "roundNews": "Hay novedades", "rounds": rounds,
    })
}

fn round(news: bool, dimmed: bool) -> TitlebarRoundView {
    TitlebarRoundView {
        id: "contrato".into(),
        name: "Contrato.pdf".into(),
        status: "Falta tu firma".into(),
        awaits_you: true,
        news,
        dimmed,
        removable: true,
    }
}

#[test]
fn without_the_new_data_the_open_menu_is_the_mass_signing_folder_under_its_heading() {
    let old = state(None);
    assert_eq!(head_heading(&old), Some("Firmar varios documentos"));
    assert_eq!(
        head_entries(&old),
        [("hdr.mass-signing-folder", "Abrir carpeta…")]
    );
    assert!(rounds(&old).is_empty());
}

#[test]
fn the_new_data_lists_pdf_folder_and_link_in_that_order_without_a_heading() {
    let new = state(Some(open_entries(serde_json::json!([]))));
    assert_eq!(head_heading(&new), None);
    assert_eq!(
        head_entries(&new),
        [
            ("hdr.open", "PDF…"),
            ("hdr.mass-signing-folder", "Carpeta…"),
            ("hdr.open-link", "Enlace…"),
        ]
    );
}

#[test]
fn the_rounds_arrive_in_the_order_the_window_sends_them() {
    let row = |id: &str| {
        serde_json::json!({
            "id": id, "name": "Acta.pdf", "status": "Caducado", "awaitsYou": false,
            "news": false, "dimmed": false, "removable": false,
        })
    };
    let new = state(Some(open_entries(serde_json::json!([row("b"), row("a")]))));
    let ids: Vec<_> = rounds(&new).iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["b", "a"]);
}

#[test]
fn a_dimmed_round_does_not_open() {
    assert_eq!(opens(&round(false, false)), Some("contrato"));
    assert_eq!(opens(&round(false, true)), None);
}

#[test]
fn a_round_announces_its_name_its_status_and_whether_it_has_news() {
    assert_eq!(
        round_announcement(&round(false, false), "Hay novedades"),
        "Contrato.pdf, Falta tu firma"
    );
    assert_eq!(
        round_announcement(&round(true, false), "Hay novedades"),
        "Contrato.pdf, Falta tu firma, Hay novedades"
    );
}

#[test]
fn each_list_may_take_what_the_other_leaves_free() {
    assert_eq!(share_room(500, 100, 200, 52), (300, 400));
}

#[test]
fn two_long_lists_halve_the_room_and_never_go_below_the_floor() {
    assert_eq!(share_room(400, 600, 600, 52), (200, 200));
    assert_eq!(share_room(400, 100, 600, 52), (200, 300));
    assert_eq!(share_room(400, 600, 100, 52), (300, 200));
    assert_eq!(share_room(60, 600, 600, 52), (52, 52));
}

#[test]
fn opening_a_link_and_opening_or_removing_a_round_reach_the_window_as_actions() {
    let sent = |action: TitlebarActionView| serde_json::to_value(action).unwrap();
    assert_eq!(
        sent(TitlebarActionView::OpenLink),
        serde_json::json!({ "action": "openLink" })
    );
    assert_eq!(
        sent(TitlebarActionView::OpenRound { id: "x".into() }),
        serde_json::json!({ "action": "openRound", "id": "x" })
    );
    assert_eq!(
        sent(TitlebarActionView::RemoveRound { id: "x".into() }),
        serde_json::json!({ "action": "removeRound", "id": "x" })
    );
}
