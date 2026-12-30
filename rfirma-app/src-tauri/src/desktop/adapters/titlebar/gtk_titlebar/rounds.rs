//! Las filas de las firmas conjuntas del popover de abrir, con su × y las flechas que las enlazan con lo demás.

use std::cell::RefCell;

use gtk::prelude::*;
use tauri::Emitter;

use super::super::super::views_titlebar::{TitlebarActionView, TitlebarRoundView};
use super::super::{opens, round_announcement, rounds, TitlebarStateView, TITLEBAR_ACTION};
use super::announce;
use super::open_menu::{first_row_to_focus, let_the_pointer_through_the_tooltip, trimmed_label};

thread_local! {
    static ROUND_IDS: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
}

pub(super) struct Rounds {
    pub(super) part: gtk::Box,
    pub(super) heading: gtk::Label,
    pub(super) list: gtk::ListBox,
}

pub(super) fn move_down_from_the_last_round_to(
    rounds: &gtk::ListBox,
    recents: &gtk::ListBox,
    clear: &gtk::ModelButton,
) {
    let recents = recents.clone();
    let clear = clear.clone();
    rounds.connect_keynav_failed(move |_, direction| {
        if direction != gtk::DirectionType::Down || !clear.is_visible() {
            return gtk::glib::Propagation::Proceed;
        }
        match first_row_to_focus(&recents) {
            Some(row) => row.grab_focus(),
            None => clear.grab_focus(),
        }
        gtk::glib::Propagation::Stop
    });
}

pub(super) fn move_up_from_the_first_round_to(
    rounds: &gtk::ListBox,
    above: Option<&(&'static str, gtk::ModelButton)>,
) {
    let Some((_, above)) = above else {
        return;
    };
    let above = above.clone();
    rounds.connect_keynav_failed(move |_, direction| {
        if direction != gtk::DirectionType::Up {
            return gtk::glib::Propagation::Proceed;
        }
        above.grab_focus();
        gtk::glib::Propagation::Stop
    });
}

pub(super) fn move_up_from_the_first_recent_to(recents: &gtk::ListBox, rounds: &gtk::ListBox) {
    let rounds = rounds.clone();
    recents.connect_keynav_failed(move |_, direction| match rounds.children().last() {
        Some(row) if direction == gtk::DirectionType::Up => {
            row.grab_focus();
            gtk::glib::Propagation::Stop
        }
        _ => gtk::glib::Propagation::Proceed,
    });
}

pub(super) fn render_rounds(
    part: &Rounds,
    window: &tauri::WebviewWindow,
    popover: &gtk::Popover,
    state: &TitlebarStateView,
) {
    for row in part.list.children() {
        part.list.remove(&row);
    }
    let shown = rounds(state);
    part.part.set_visible(!shown.is_empty());
    ROUND_IDS.with(|ids| {
        *ids.borrow_mut() = shown
            .iter()
            .map(|round| opens(round).map(str::to_owned))
            .collect();
    });
    let Some(entries) = &state.open_entries else {
        return;
    };
    part.heading.set_text(&entries.rounds_heading);
    for round in shown {
        let row = round_row(round, &entries.round_news);
        if round.removable {
            add_the_remove_button(&row, round, &entries.remove_round, window, popover);
        }
        row.show_all();
        part.list.add(&row);
    }
}

fn round_row(round: &TitlebarRoundView, news: &str) -> gtk::ListBoxRow {
    let name = trimmed_label(gtk::pango::EllipsizeMode::Middle, "rfirma-recent-name");
    name.set_text(&round.name);
    let status = trimmed_label(gtk::pango::EllipsizeMode::End, "rfirma-recent-location");
    status.set_text(&round.status);
    status.style_context().add_class(if round.awaits_you {
        "rfirma-round-yours"
    } else {
        "dim-label"
    });
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
    lines.pack_start(&name, false, false, 0);
    lines.pack_start(&status, false, false, 0);
    if round.dimmed {
        lines.style_context().add_class("rfirma-round-dimmed");
    }
    let across = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    across.pack_start(&lines, true, true, 0);
    if round.news {
        let dot = gtk::Label::new(Some("\u{25cf}"));
        dot.style_context().add_class("rfirma-round-news");
        across.pack_start(&dot, false, false, 0);
    }
    let row = gtk::ListBoxRow::new();
    row.set_activatable(opens(round).is_some());
    row.add(&across);
    announce(&row, &round_announcement(round, news));
    row
}

fn add_the_remove_button(
    row: &gtk::ListBoxRow,
    round: &TitlebarRoundView,
    label: &str,
    window: &tauri::WebviewWindow,
    popover: &gtk::Popover,
) {
    let remove = gtk::Button::from_icon_name(Some("window-close-symbolic"), gtk::IconSize::Menu);
    remove.set_relief(gtk::ReliefStyle::None);
    remove.set_valign(gtk::Align::Center);
    remove.style_context().add_class("rfirma-round-remove");
    remove.set_tooltip_text(Some(label));
    announce(&remove, &format!("{label}, {}", round.name));
    let_the_pointer_through_the_tooltip(&remove);
    let window = window.clone();
    let popover = popover.clone();
    let id = round.id.clone();
    remove.connect_clicked(move |_| {
        let _ = window.emit(
            TITLEBAR_ACTION,
            TitlebarActionView::RemoveRound { id: id.clone() },
        );
        popover.popdown();
    });
    if let Some(across) = row.child().and_downcast::<gtk::Box>() {
        across.pack_end(&remove, false, false, 0);
    }
}

pub(super) fn open_the_round_on_activation(
    window: &tauri::WebviewWindow,
    list: &gtk::ListBox,
    popover: &gtk::Popover,
) {
    let window = window.clone();
    let popover = popover.clone();
    list.connect_row_activated(move |_, row| {
        let id = usize::try_from(row.index())
            .ok()
            .and_then(|index| ROUND_IDS.with(|ids| ids.borrow().get(index).cloned().flatten()));
        if let Some(id) = id {
            let _ = window.emit(TITLEBAR_ACTION, TitlebarActionView::OpenRound { id });
            popover.popdown();
        }
    });
}
