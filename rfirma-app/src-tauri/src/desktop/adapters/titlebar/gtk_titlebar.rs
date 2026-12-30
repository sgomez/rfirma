//! Los widgets GTK de la barra de título: la barra, sus acciones y el ☰; no decide cuándo aplicar un estado ni qué dice una fila.

use std::cell::RefCell;

use gtk::prelude::*;
use tauri::Emitter;

use super::super::views_titlebar::TitlebarActionView;
use super::{Pacing, TitlebarStateView, TITLEBAR_ACTION};
use open_menu::{recents_popover, Recents};

mod open_menu;
mod rounds;

const ACTIONS: [(&str, TitlebarActionView); 8] = [
    ("open", TitlebarActionView::Open),
    ("status", TitlebarActionView::Status),
    ("preferences", TitlebarActionView::Preferences),
    ("feedback", TitlebarActionView::Feedback),
    ("about", TitlebarActionView::About),
    ("clear-recents", TitlebarActionView::ClearRecents),
    ("mass-signing-folder", TitlebarActionView::MassSigningFolder),
    ("open-link", TitlebarActionView::OpenLink),
];

const TITLEBAR_POPOVER_CLASS: &str = "rfirma-titlebar-popover";

const TITLEBAR_POPOVER_CSS: &str = "
    popover.rfirma-titlebar-popover {
        padding: 6px;
        border-radius: 12px;
    }
    popover.rfirma-titlebar-popover modelbutton {
        min-height: 32px;
        padding: 0 12px;
        margin: 1px 0;
        border-radius: 6px;
    }
    popover.rfirma-titlebar-popover modelbutton:hover,
    popover.rfirma-titlebar-popover list row:hover {
        color: @theme_fg_color;
        background-color: alpha(@theme_fg_color, 0.08);
        background-image: none;
    }
    popover.rfirma-titlebar-popover separator {
        margin: 4px 0;
    }
    popover.rfirma-titlebar-popover .rfirma-recents-heading {
        padding: 6px 12px 4px;
        font-size: 13px;
        font-weight: bold;
    }
    popover.rfirma-titlebar-popover scrolledwindow,
    popover.rfirma-titlebar-popover viewport,
    popover.rfirma-titlebar-popover list {
        background-color: transparent;
        border: none;
    }
    popover.rfirma-titlebar-popover list row {
        padding: 6px 12px;
        margin: 1px 0;
        border-radius: 6px;
    }
    popover.rfirma-titlebar-popover list row:disabled {
        opacity: 0.45;
    }
    popover.rfirma-titlebar-popover .rfirma-recent-name {
        font-size: 13px;
    }
    popover.rfirma-titlebar-popover .rfirma-recent-location {
        font-size: 12px;
    }
    popover.rfirma-titlebar-popover .rfirma-round-yours {
        font-weight: bold;
    }
    popover.rfirma-titlebar-popover .rfirma-round-dimmed {
        opacity: 0.45;
    }
    popover.rfirma-titlebar-popover .rfirma-round-news {
        color: @theme_selected_bg_color;
        font-size: 11px;
    }
    popover.rfirma-titlebar-popover button.rfirma-round-remove {
        min-width: 28px;
        min-height: 28px;
        padding: 0;
        opacity: 0;
    }
    popover.rfirma-titlebar-popover row:hover button.rfirma-round-remove,
    popover.rfirma-titlebar-popover row:focus button.rfirma-round-remove,
    popover.rfirma-titlebar-popover button.rfirma-round-remove:hover,
    popover.rfirma-titlebar-popover button.rfirma-round-remove:focus {
        opacity: 1;
    }
";

struct Widgets {
    split: gtk::Box,
    open: gtk::Button,
    recents_button: gtk::MenuButton,
    recents: Recents,
    warning: gtk::Button,
    menu: gtk::MenuButton,
    window: tauri::WebviewWindow,
}

thread_local! {
    static WIDGETS: RefCell<Option<Widgets>> = const { RefCell::new(None) };
    static PACING: RefCell<Pacing<TitlebarStateView>> = const { RefCell::new(Pacing::new()) };
}

fn install_popover_style() {
    let Some(screen) = gtk::gdk::Screen::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    if provider
        .load_from_data(TITLEBAR_POPOVER_CSS.as_bytes())
        .is_ok()
    {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn style_popover(button: &gtk::MenuButton) {
    if let Some(popover) = button.popover() {
        popover.style_context().add_class(TITLEBAR_POPOVER_CLASS);
    }
}

pub(super) fn mount(window: &tauri::WebviewWindow, gtk_window: &gtk::ApplicationWindow) {
    install_popover_style();
    let header = gtk::HeaderBar::new();
    header.set_show_close_button(true);
    header.set_title(Some("rFirma"));
    gtk_window.set_titlebar(Some(&header));
    gtk_window.insert_action_group("hdr", Some(&actions(window)));

    let open = gtk::Button::new();
    open.set_focus_on_click(false);
    open.set_action_name(Some("hdr.open"));

    let recents_button = gtk::MenuButton::new();
    recents_button.set_focus_on_click(false);
    let recents = recents_popover(window, &recents_button);

    let split = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    split.style_context().add_class("linked");
    split.pack_start(&open, false, false, 0);
    split.pack_start(&recents_button, false, false, 0);

    let warning =
        gtk::Button::from_icon_name(Some("dialog-warning-symbolic"), gtk::IconSize::Button);
    warning.set_focus_on_click(false);
    warning.set_action_name(Some("hdr.status"));

    let menu = gtk::MenuButton::new();
    menu.set_focus_on_click(false);
    menu.set_image(Some(&gtk::Image::from_icon_name(
        Some("open-menu-symbolic"),
        gtk::IconSize::Button,
    )));

    header.pack_start(&split);
    header.pack_end(&menu);
    header.pack_end(&warning);
    header.show_all();
    split.set_visible(false);
    recents_button.set_visible(false);
    warning.set_visible(false);
    menu.set_visible(false);

    open_the_menu_on_f10(gtk_window, &menu);
    apply_the_pending_state_on_close(&recents_button);
    apply_the_pending_state_on_close(&menu);
    WIDGETS.with(|widgets| {
        *widgets.borrow_mut() = Some(Widgets {
            split,
            open,
            recents_button,
            recents,
            warning,
            menu,
            window: window.clone(),
        });
    });
}

pub(super) fn apply(state: &TitlebarStateView) {
    let Some(menu_open) = WIDGETS.with(|widgets| {
        widgets
            .borrow()
            .as_ref()
            .map(|widgets| widgets.recents_button.is_active() || widgets.menu.is_active())
    }) else {
        return;
    };
    let now = PACING.with(|pacing| pacing.borrow_mut().arrive(state.clone(), menu_open));
    if let Some(state) = now {
        render(&state);
    }
}

fn apply_the_pending_state_on_close(button: &gtk::MenuButton) {
    button.connect_toggled(|button| {
        if button.is_active() {
            return;
        }
        let pending = PACING.with(|pacing| pacing.borrow_mut().menu_closed());
        if let Some(state) = pending {
            render(&state);
        }
    });
}

fn render(state: &TitlebarStateView) {
    WIDGETS.with(|widgets| {
        let widgets = widgets.borrow();
        let Some(widgets) = widgets.as_ref() else {
            return;
        };
        let labels = &state.labels;
        widgets.open.set_label(&labels.open);
        widgets.open.set_tooltip_text(Some(&labels.open_tooltip));
        widgets.split.set_visible(state.open_visible);
        name(&widgets.recents_button, &labels.open_menu);
        open_menu::render(&widgets.recents, &widgets.window, state);
        widgets.recents_button.set_visible(true);
        name(&widgets.warning, &labels.warning);
        widgets.warning.set_visible(state.warning_visible);
        name(&widgets.menu, &labels.menu);
        widgets.menu.set_menu_model(Some(&menu_model(state)));
        style_popover(&widgets.menu);
        widgets.menu.set_visible(true);
    });
}

fn actions(window: &tauri::WebviewWindow) -> gio::SimpleActionGroup {
    let group = gio::SimpleActionGroup::new();
    for (name, view) in ACTIONS {
        let action = gio::SimpleAction::new(name, None);
        let window = window.clone();
        action.connect_activate(move |_, _| {
            let _ = window.emit(TITLEBAR_ACTION, view.clone());
        });
        group.add_action(&action);
    }
    group
}

fn menu_model(state: &TitlebarStateView) -> gio::Menu {
    let labels = &state.labels;
    let installation = gio::Menu::new();
    installation.append(Some(&labels.status), Some("hdr.status"));
    let application = gio::Menu::new();
    application.append(Some(&labels.preferences), Some("hdr.preferences"));
    application.append(Some(&labels.feedback), Some("hdr.feedback"));
    application.append(Some(&labels.about), Some("hdr.about"));
    let model = gio::Menu::new();
    model.append_section(None, &installation);
    model.append_section(None, &application);
    model
}

fn name(widget: &impl IsA<gtk::Widget>, label: &str) {
    widget.set_tooltip_text(Some(label));
    announce(widget, label);
}

fn announce(widget: &impl IsA<gtk::Widget>, label: &str) {
    if let Some(accessible) = widget.accessible() {
        gtk::atk::prelude::AtkObjectExt::set_name(&accessible, label);
    }
}

fn open_the_menu_on_f10(gtk_window: &gtk::ApplicationWindow, menu: &gtk::MenuButton) {
    let menu = menu.clone();
    gtk_window.connect_key_press_event(move |_, event| {
        let bare = !event
            .state()
            .intersects(gtk::accelerator_get_default_mod_mask());
        if event.keyval() == gtk::gdk::keys::constants::F10 && bare && menu.is_visible() {
            menu.set_active(true);
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
}
