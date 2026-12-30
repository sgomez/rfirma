//! Conexión `wss://` local con la sede para la recepción de operaciones (ADR-0005).

pub(crate) mod acceptor;
mod before_the_request;
pub mod bind;
pub mod conversation;
pub(crate) mod occupant;
pub mod reply;
pub mod server;

pub use bind::{bind_first_free, LoopbackListeners, THE_PORT_OF_THE_THIRD_PROTOCOL};
pub use conversation::{answer, Answer, ECHO_OK};
pub use reply::ReplyHandle;
pub use server::{open, serve, SiteOperations};
