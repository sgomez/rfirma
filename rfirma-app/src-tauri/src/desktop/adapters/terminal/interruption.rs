//! El Ctrl-C del proceso mientras corre una Firma en lote: el primero se apunta y el segundo mata en el acto (ADR-0041).

use std::sync::atomic::{AtomicBool, Ordering};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_ctrl_c(_signal: libc::c_int) {
    if INTERRUPTED.swap(true, Ordering::SeqCst) {
        // SAFETY: signal y raise son async-signal-safe; devuelven a SIGINT su acción de matar.
        unsafe {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            libc::raise(libc::SIGINT);
        }
    }
}

/// Desde aquí, el primer Ctrl-C se apunta y el segundo mata el proceso.
pub fn watch() {
    let handler = on_ctrl_c as extern "C" fn(libc::c_int);
    // SAFETY: el manejador solo toca un atómico y, la segunda vez, funciones async-signal-safe.
    unsafe { libc::signal(libc::SIGINT, handler as libc::sighandler_t) };
}

/// Si ha llegado un Ctrl-C desde `watch`.
pub fn arrived() -> bool {
    INTERRUPTED.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests;
