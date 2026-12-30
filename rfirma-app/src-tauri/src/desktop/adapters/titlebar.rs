//! La barra de título nativa de GTK de la ventana principal en Linux, con la composición de WebKitGTK que piden sus popovers, y nada en el resto; solo se prueba cuándo aplicar un estado y qué dice cada reciente.

use super::views_titlebar::TitlebarStateView;

/// Nombre del evento con el que cada control de la barra llega a la ventana.
pub const TITLEBAR_ACTION: &str = "titlebar-action";

/// Si la ventana principal nace oculta para montarle la barra antes de mostrarla.
pub const BUILT_HIDDEN: bool = cfg!(target_os = "linux");

/// Apaga en WebKitGTK lo que rompe en esta sesión, antes de crear ningún webview (ADR-0007).
#[cfg(target_os = "linux")]
pub fn keep_the_popovers_clear() {
    use super::webkit_renderer::the_switch_for_this_session;
    if let Some(switch) = the_switch_for_this_session(|name| std::env::var(name).ok()) {
        std::env::set_var(switch, "1");
    }
}

/// Fuera de Linux no hay WebKitGTK.
#[cfg(not(target_os = "linux"))]
pub fn keep_the_popovers_clear() {}

/// Monta la barra en la ventana principal, aún oculta, y la muestra.
#[cfg(target_os = "linux")]
pub fn mount_and_show(window: &tauri::WebviewWindow) {
    if let Ok(gtk_window) = window.gtk_window() {
        gtk_titlebar::mount(window, &gtk_window);
    }
    let _ = window.show();
}

/// Monta la barra en la ventana principal, aún oculta, y la muestra.
#[cfg(not(target_os = "linux"))]
pub fn mount_and_show(_window: &tauri::WebviewWindow) {}

/// Aplica a la barra el estado que manda la ventana; solo en el hilo principal.
#[cfg(target_os = "linux")]
pub fn apply(state: &TitlebarStateView) {
    gtk_titlebar::apply(state);
}

/// Aplica a la barra el estado que manda la ventana; solo en el hilo principal.
#[cfg(not(target_os = "linux"))]
pub fn apply(_state: &TitlebarStateView) {}

/// Qué hacer con un estado que llega a la barra.
#[cfg(any(target_os = "linux", test))]
#[derive(Debug, PartialEq, Eq)]
pub enum Arrival {
    /// Es el último aplicado: no se toca nada.
    Ignore,
    /// Hay un menú abierto: espera a que se cierre.
    Defer,
    /// Se aplica ya.
    Apply,
}

/// Decide qué hacer con un estado nuevo según el último aplicado y si hay un menú abierto.
#[cfg(any(target_os = "linux", test))]
pub fn decide<T: PartialEq>(applied: Option<&T>, arrived: &T, menu_open: bool) -> Arrival {
    if applied == Some(arrived) {
        Arrival::Ignore
    } else if menu_open {
        Arrival::Defer
    } else {
        Arrival::Apply
    }
}

/// El último estado aplicado a la barra y el que espera a que se cierre un menú.
#[cfg(any(target_os = "linux", test))]
pub struct Pacing<T> {
    applied: Option<T>,
    pending: Option<T>,
}

#[cfg(any(target_os = "linux", test))]
impl<T: PartialEq + Clone> Default for Pacing<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(target_os = "linux", test))]
impl<T: PartialEq + Clone> Pacing<T> {
    /// Una barra a la que aún no se le ha aplicado nada.
    pub const fn new() -> Self {
        Self {
            applied: None,
            pending: None,
        }
    }

    /// Recibe un estado y devuelve el que hay que aplicar ya, si hay.
    pub fn arrive(&mut self, arrived: T, menu_open: bool) -> Option<T> {
        match decide(self.applied.as_ref(), &arrived, menu_open) {
            Arrival::Ignore => {
                self.pending = None;
                None
            }
            Arrival::Defer => {
                self.pending = Some(arrived);
                None
            }
            Arrival::Apply => {
                self.pending = None;
                self.applied = Some(arrived.clone());
                Some(arrived)
            }
        }
    }

    /// Al cerrarse un menú, devuelve el estado pendiente que hay que aplicar, si hay.
    pub fn menu_closed(&mut self) -> Option<T> {
        let pending = self.pending.take()?;
        self.arrive(pending, false)
    }
}

/// La segunda línea de la fila de un reciente: su ubicación, «No se encuentra» o nada.
#[cfg(any(target_os = "linux", test))]
pub fn second_line<'a>(
    recent: &'a super::views_titlebar::TitlebarRecentView,
    not_found: &'a str,
) -> &'a str {
    if recent.found {
        recent.location.as_deref().unwrap_or_default()
    } else {
        not_found
    }
}

/// Lo que la fila de un reciente anuncia al lector de pantalla.
#[cfg(any(target_os = "linux", test))]
pub fn announcement(recent: &super::views_titlebar::TitlebarRecentView, not_found: &str) -> String {
    let signed = if recent.signed { " \u{2713}" } else { "" };
    match second_line(recent, not_found) {
        "" => format!("{}{signed}", recent.name),
        line => format!("{}{signed}, {line}", recent.name),
    }
}

/// La ruta absoluta del documento de un reciente, con `~/` desplegado; nada si no tiene ubicación.
#[cfg(any(target_os = "linux", test))]
pub fn tooltip(
    recent: &super::views_titlebar::TitlebarRecentView,
    home: Option<&std::path::Path>,
) -> Option<String> {
    let location = recent.location.as_deref()?;
    let folder = match (location.strip_prefix("~/"), home) {
        (Some(inside), Some(home)) => format!("{}/{inside}", home.display()),
        _ => location.to_owned(),
    };
    Some(format!("{}/{}", folder.trim_end_matches('/'), recent.name))
}

/// El rótulo que encabeza las entradas de abrir, que solo existe mientras no llegan las nuevas.
#[cfg(any(target_os = "linux", test))]
pub fn head_heading(state: &TitlebarStateView) -> Option<&str> {
    match state.open_entries {
        Some(_) => None,
        None => Some(&state.labels.mass_signing),
    }
}

/// Las entradas que encabezan el menú del botón de abrir, como acción y texto, en orden.
#[cfg(any(target_os = "linux", test))]
pub fn head_entries(state: &TitlebarStateView) -> Vec<(&'static str, &str)> {
    match &state.open_entries {
        Some(entries) => vec![
            ("hdr.open", &entries.pdf),
            ("hdr.mass-signing-folder", &entries.folder),
            ("hdr.open-link", &entries.link),
        ],
        None => vec![("hdr.mass-signing-folder", &state.labels.mass_signing_folder)],
    }
}

/// Las firmas conjuntas que pinta el menú; ninguna si la ventana no las manda.
#[cfg(any(target_os = "linux", test))]
pub fn rounds(state: &TitlebarStateView) -> &[super::views_titlebar::TitlebarRoundView] {
    state
        .open_entries
        .as_ref()
        .map_or(&[], |entries| &entries.rounds)
}

/// El identificador que abre una fila; ninguno si está atenuada.
#[cfg(any(target_os = "linux", test))]
pub fn opens(round: &super::views_titlebar::TitlebarRoundView) -> Option<&str> {
    (!round.dimmed).then_some(&round.id)
}

/// Lo que la fila de una firma conjunta anuncia al lector de pantalla.
#[cfg(any(target_os = "linux", test))]
pub fn round_announcement(round: &super::views_titlebar::TitlebarRoundView, news: &str) -> String {
    let line = format!("{}, {}", round.name, round.status);
    if round.news {
        format!("{line}, {news}")
    } else {
        line
    }
}

/// El alto máximo de las firmas conjuntas y de los recientes: cada lista cede a la otra hasta la mitad, sin bajar de `floor`.
#[cfg(any(target_os = "linux", test))]
pub fn share_room(room: i32, rounds: i32, recents: i32, floor: i32) -> (i32, i32) {
    let left_by = |other: i32| (room - other.min(room / 2)).max(floor);
    (left_by(recents), left_by(rounds))
}

#[cfg(target_os = "linux")]
mod gtk_titlebar;

#[cfg(test)]
mod tests;
