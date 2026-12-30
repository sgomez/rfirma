//! El popover del botón de abrir de la barra GTK: las entradas que lo encabezan, los recientes y el alto de sus listas.

use std::cell::RefCell;

use gtk::prelude::*;
use tauri::Emitter;

use super::super::super::views_titlebar::{TitlebarActionView, TitlebarRecentView};
use super::super::{
    announcement, head_entries, head_heading, second_line, share_room, tooltip, TitlebarStateView,
    TITLEBAR_ACTION,
};
use super::rounds::{self, Rounds};
use super::{announce, TITLEBAR_POPOVER_CLASS};
use crate::documents::domain::recents::CAPACITY as RECENTS_CAPACITY;

const RECENTS_CONTENT_WIDTH: i32 = 368;
const RECENTS_CHROME_HEIGHT: i32 = 210;
const ROUNDS_CHROME_HEIGHT: i32 = 110;
const RECENTS_MIN_LIST_HEIGHT: i32 = 52;

const HEAD_ACTIONS: [&str; 3] = ["hdr.open", "hdr.mass-signing-folder", "hdr.open-link"];

struct RecentRow {
    row: gtk::ListBoxRow,
    name: gtk::Label,
    second: gtk::Label,
}

struct Head {
    heading: gtk::Label,
    entries: Vec<(&'static str, gtk::ModelButton)>,
}

pub(super) struct Recents {
    head: Head,
    rounds: Rounds,
    part: gtk::Box,
    heading: gtk::Label,
    rows: Vec<RecentRow>,
    clear: gtk::ModelButton,
    popover: gtk::Popover,
}

thread_local! {
    static RECENT_PATHS: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
}

fn section_heading() -> gtk::Label {
    let heading = gtk::Label::new(None);
    heading.set_xalign(0.0);
    heading.style_context().add_class("rfirma-recents-heading");
    heading.style_context().add_class("dim-label");
    heading
}

fn action_button(action: &str) -> gtk::ModelButton {
    let button = gtk::ModelButton::new();
    button.set_action_name(Some(action));
    button
}

fn head() -> Head {
    Head {
        heading: section_heading(),
        entries: HEAD_ACTIONS
            .map(|action| (action, action_button(action)))
            .into(),
    }
}

fn separator() -> gtk::Separator {
    gtk::Separator::new(gtk::Orientation::Horizontal)
}

fn entry_list() -> (gtk::ListBox, gtk::ScrolledWindow) {
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    let scroller = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_propagate_natural_height(true);
    scroller.add(&list);
    (list, scroller)
}

fn section(heading: &gtk::Label, scroller: &gtk::ScrolledWindow) -> gtk::Box {
    let part = gtk::Box::new(gtk::Orientation::Vertical, 0);
    part.pack_start(&separator(), false, false, 0);
    part.pack_start(heading, false, false, 0);
    part.pack_start(scroller, true, true, 0);
    part
}

pub(super) fn recents_popover(window: &tauri::WebviewWindow, button: &gtk::MenuButton) -> Recents {
    let head = head();
    let rounds_heading = section_heading();
    let (rounds_list, rounds_scroller) = entry_list();
    let rounds_part = section(&rounds_heading, &rounds_scroller);

    let heading = section_heading();
    let (list, scroller) = entry_list();
    let rows: Vec<RecentRow> = (0..RECENTS_CAPACITY).map(|_| recent_row(&list)).collect();
    let clear = action_button("hdr.clear-recents");
    let part = section(&heading, &scroller);
    part.pack_start(&separator(), false, false, 0);
    part.pack_start(&clear, false, false, 0);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_size_request(RECENTS_CONTENT_WIDTH, -1);
    content.pack_start(&head.heading, false, false, 0);
    for (_, entry) in &head.entries {
        content.pack_start(entry, false, false, 0);
    }
    content.pack_start(&rounds_part, true, true, 0);
    content.pack_start(&part, true, true, 0);
    content.show_all();

    let popover = gtk::Popover::new(Some(button));
    popover.style_context().add_class(TITLEBAR_POPOVER_CLASS);
    popover.add(&content);
    button.set_popover(Some(&popover));

    open_the_recent_on_activation(window, &list, &popover);
    rounds::open_the_round_on_activation(window, &rounds_list, &popover);
    move_down_from_the_last_row_to(&list, &clear);
    rounds::move_down_from_the_last_round_to(&rounds_list, &list, &clear);
    rounds::move_up_from_the_first_round_to(&rounds_list, head.entries.last());
    rounds::move_up_from_the_first_recent_to(&list, &rounds_list);
    fit_the_lists_and_focus_them_on_open(
        button,
        &popover,
        [(&rounds_scroller, &rounds_list), (&scroller, &list)],
    );

    Recents {
        head,
        rounds: Rounds {
            part: rounds_part,
            heading: rounds_heading,
            list: rounds_list,
        },
        part,
        heading,
        rows,
        clear,
        popover,
    }
}

fn recent_row(list: &gtk::ListBox) -> RecentRow {
    let name = trimmed_label(gtk::pango::EllipsizeMode::Middle, "rfirma-recent-name");
    let second = trimmed_label(gtk::pango::EllipsizeMode::End, "rfirma-recent-location");
    second.style_context().add_class("dim-label");
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
    lines.pack_start(&name, false, false, 0);
    lines.pack_start(&second, false, false, 0);
    let row = gtk::ListBoxRow::new();
    row.add(&lines);
    let_the_pointer_through_the_tooltip(&row);
    list.add(&row);
    RecentRow { row, name, second }
}

pub(super) fn let_the_pointer_through_the_tooltip(widget: &impl IsA<gtk::Widget>) {
    widget.connect_query_tooltip(|_, _, _, _, _| {
        for window in gtk::Window::list_toplevels() {
            if window.type_().name() == "GtkTooltipWindow" {
                window.input_shape_combine_region(Some(&gtk::cairo::Region::create()));
            }
        }
        false
    });
}

pub(super) fn trimmed_label(ellipsis: gtk::pango::EllipsizeMode, class: &str) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_ellipsize(ellipsis);
    label.set_max_width_chars(1);
    label.style_context().add_class(class);
    label
}

fn open_the_recent_on_activation(
    window: &tauri::WebviewWindow,
    list: &gtk::ListBox,
    popover: &gtk::Popover,
) {
    let window = window.clone();
    let popover = popover.clone();
    list.connect_row_activated(move |_, row| {
        let path = usize::try_from(row.index()).ok().and_then(|index| {
            RECENT_PATHS.with(|paths| paths.borrow().get(index).cloned().flatten())
        });
        if let Some(path) = path {
            let _ = window.emit(TITLEBAR_ACTION, TitlebarActionView::Recent { path });
            popover.popdown();
        }
    });
}

fn move_down_from_the_last_row_to(list: &gtk::ListBox, clear: &gtk::ModelButton) {
    let clear = clear.clone();
    list.connect_keynav_failed(move |_, direction| {
        if direction == gtk::DirectionType::Down {
            clear.grab_focus();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
}

pub(super) fn first_row_to_focus(list: &gtk::ListBox) -> Option<gtk::Widget> {
    list.children().into_iter().find(|row| {
        row.is_visible()
            && row.is_sensitive()
            && row
                .downcast_ref::<gtk::ListBoxRow>()
                .is_some_and(ListBoxRowExt::is_activatable)
    })
}

fn natural_height(list: &gtk::ListBox) -> i32 {
    if list.parent().is_some_and(|parent| parent.is_visible()) {
        list.preferred_height().1
    } else {
        0
    }
}

fn fit_the_lists_and_focus_them_on_open(
    button: &gtk::MenuButton,
    popover: &gtk::Popover,
    [(rounds_scroller, rounds), (scroller, recents)]: [(&gtk::ScrolledWindow, &gtk::ListBox); 2],
) {
    let button = button.clone();
    let (rounds_scroller, rounds) = (rounds_scroller.clone(), rounds.clone());
    let (scroller, recents) = (scroller.clone(), recents.clone());
    popover.connect_map(move |_| {
        let chrome = match first_row_to_focus(&rounds) {
            Some(_) => RECENTS_CHROME_HEIGHT + ROUNDS_CHROME_HEIGHT,
            None => RECENTS_CHROME_HEIGHT,
        };
        let (for_rounds, for_recents) = share_room(
            room_below(&button, chrome),
            natural_height(&rounds),
            natural_height(&recents),
            RECENTS_MIN_LIST_HEIGHT,
        );
        rounds_scroller.set_max_content_height(for_rounds);
        scroller.set_max_content_height(for_recents);
        if let Some(row) = first_row_to_focus(&rounds).or_else(|| first_row_to_focus(&recents)) {
            row.grab_focus();
        }
    });
}

fn room_below(button: &gtk::MenuButton, chrome: i32) -> i32 {
    let Some(toplevel) = button.toplevel() else {
        return RECENTS_MIN_LIST_HEIGHT;
    };
    let bottom = button
        .translate_coordinates(&toplevel, 0, button.allocated_height())
        .map_or(0, |(_, y)| y);
    toplevel.allocated_height() - bottom - chrome
}

fn render_head(head: &Head, state: &TitlebarStateView) {
    let heading = head_heading(state);
    head.heading.set_text(heading.unwrap_or_default());
    head.heading.set_visible(heading.is_some());
    let shown = head_entries(state);
    for (action, button) in &head.entries {
        let text = shown.iter().find(|(one, _)| one == action);
        button.set_text(text.map(|(_, text)| *text));
        button.set_visible(text.is_some());
    }
}

fn render_recents(recents: &Recents, state: &TitlebarStateView) {
    let labels = &state.labels;
    recents.part.set_visible(!state.recents.is_empty());
    recents.heading.set_text(&labels.recents);
    recents.clear.set_text(Some(&labels.clear_recents));
    for (index, row) in recents.rows.iter().enumerate() {
        match state.recents.get(index) {
            Some(recent) => fill_row(row, recent, &labels.not_found),
            None => row.row.set_visible(false),
        }
    }
    RECENT_PATHS.with(|paths| {
        *paths.borrow_mut() = state
            .recents
            .iter()
            .map(|recent| recent.found.then(|| recent.path.clone()))
            .collect();
    });
}

fn fill_row(row: &RecentRow, recent: &TitlebarRecentView, not_found: &str) {
    row.name.set_markup(&name_markup(recent));
    row.second.set_text(second_line(recent, not_found));
    announce(&row.row, &announcement(recent, not_found));
    let home = gtk::glib::home_dir();
    row.row
        .set_tooltip_text(tooltip(recent, Some(&home)).as_deref());
    row.row.set_sensitive(recent.found);
    row.row.set_visible(true);
}

fn name_markup(recent: &TitlebarRecentView) -> String {
    let name = gtk::glib::markup_escape_text(&recent.name);
    if recent.signed {
        format!("{name} <span alpha=\"60%\">\u{2713}</span>")
    } else {
        name.to_string()
    }
}

pub(super) fn render(recents: &Recents, window: &tauri::WebviewWindow, state: &TitlebarStateView) {
    render_head(&recents.head, state);
    rounds::render_rounds(&recents.rounds, window, &recents.popover, state);
    render_recents(recents, state);
}
