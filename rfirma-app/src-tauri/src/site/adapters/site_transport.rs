//! El transporte de producción de la sede: elige entre `wss` sobre loopback, el servicio local y el servidor intermedio según la ubicación del canal.

use std::sync::Arc;

use tauri::Manager as _;

use super::tls::LocalCaStore;
use crate::site::application::errand::Transport as _;
use crate::site::domain::channel::{ChannelDuty, ChannelError, ChannelLocation, OpenChannel};
use crate::site::SiteRoot;

/// Transporte de producción: `wss` sobre loopback o servidor intermedio, según la ubicación de canal.
pub fn the_transport(
    store: &LocalCaStore,
    app: &tauri::AppHandle,
) -> impl Fn(&ChannelLocation, ChannelDuty) -> Result<OpenChannel, ChannelError> + 'static {
    let inbox = super::window::the_inbox(app);

    let wss = super::transport::LoopbackWss::new(store.clone(), inbox.clone());

    let service = super::service::RawTlsService::new(store.clone(), inbox.clone());

    let relay = super::relay::Relay::new(
        Arc::new(super::servlets::RelayServlets::default()),
        inbox,
        {
            let handle = app.clone();
            Arc::new(move |refusal| {
                super::window::note_a_relay_failure(&handle, refusal);
            })
        },
        tauri::async_runtime::handle().inner().clone(),
    )
    .minding_the_live_errand({
        let handle = app.clone();
        move || handle.state::<SiteRoot>().errand.current().is_some()
    });

    move |location, duty| match location {
        ChannelLocation::Relay(_) => relay.open(location, duty),
        ChannelLocation::Service(_) => service.open(location, duty),
        _ => wss.open(location, duty),
    }
}
