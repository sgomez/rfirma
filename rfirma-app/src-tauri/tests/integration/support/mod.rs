//! Los andamios que comparten varios módulos del binario único.

pub mod channel;
pub mod fake_drive;
pub mod fake_google;
pub mod google_session;
#[path = "../../native_cycle/support.rs"]
pub mod native_cycle;
pub mod round_machine;
pub mod round_memory;
pub mod round_on_drive;
pub mod versions_by_hand;
