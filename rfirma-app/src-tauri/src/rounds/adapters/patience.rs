//! Cuánto se espera como mucho a que acabe una descarga o una subida, según lo que ocupa; no sabe de Drive.

use std::io::{self, Read};
use std::sync::Arc;
use std::time::Duration;

/// Cuánto ha pasado desde un instante cualquiera, siempre el mismo.
pub type Clock = Arc<dyn Fn() -> Duration + Send + Sync>;

/// Lo que se espera aunque no se mueva ni un byte.
pub const WITHOUT_MOVING: Duration = Duration::from_secs(120);

/// Lo más despacio que puede ir una conexión para que se la siga esperando.
const SLOWEST_BYTES_PER_SECOND: u64 = 32 * 1024;

/// Lo que se espera como mucho a que pasen tantos bytes.
pub fn longest_for(bytes: u64) -> Duration {
    WITHOUT_MOVING + Duration::from_secs(bytes / SLOWEST_BYTES_PER_SECOND)
}

/// Lo que se lee de `inner`, que falla si a esa hora no ha acabado.
pub struct Timed<R> {
    inner: R,
    clock: Clock,
    until: Duration,
}

impl<R> Timed<R> {
    /// Lo de `inner`, que tiene tantos bytes y empezó a moverse en `since`.
    pub fn of(inner: R, clock: Clock, since: Duration, bytes: u64) -> Self {
        Self {
            inner,
            clock,
            until: since + longest_for(bytes),
        }
    }
}

impl<R: Read> Read for Timed<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if (self.clock)() > self.until {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.inner.read(buffer)
    }
}
