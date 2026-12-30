//! El buzón del canal conectado al trámite vivo: qué hace el trámite con cada aviso; no cómo se atiende una operación.

use crate::site::domain::protocol::AfirmaUrl;
use crate::site::domain::site_origin::SiteOrigin;
use crate::site::ports::{Inbox, ReplyHandle};

use super::LiveErrand;

/// El buzón que lleva cada aviso del canal al trámite que presta `with_the_errand`, y cada operación a `operations`.
pub fn inbox_to_the_errand(
    with_the_errand: impl Fn(&dyn Fn(&LiveErrand)) + Clone + Send + Sync + 'static,
    operations: impl Fn(AfirmaUrl, SiteOrigin, ReplyHandle) + Send + Sync + 'static,
) -> Inbox {
    let telling = |notice: fn(&LiveErrand)| {
        let with_the_errand = with_the_errand.clone();
        move || with_the_errand(&notice)
    };
    let of_the_connections = with_the_errand.clone();
    Inbox::of(telling(LiveErrand::browser_arrived), operations)
        .when_the_first_client_leaves(telling(LiveErrand::the_first_client_left))
        .when_the_channel_idles(telling(LiveErrand::the_channel_went_idle))
        .when_the_site_calls_again(telling(LiveErrand::the_site_calls_again))
        .when_a_connection_gives_a_sign(move |connection, sign| {
            of_the_connections(&|live| live.connection_gave(connection, sign));
        })
}
