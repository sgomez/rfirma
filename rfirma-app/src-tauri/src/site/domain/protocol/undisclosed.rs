//! `Undisclosed`, lo que declara la sede y puede llevar contraseñas: se lee como lo que envuelve, pero su `Debug` no lo enseña.

use std::fmt;
use std::ops::{Deref, DerefMut};

/// Un valor cuyo `Debug` no dice qué lleva dentro.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Undisclosed<T>(T);

impl<T> From<T> for Undisclosed<T> {
    fn from(value: T) -> Self {
        Self(value)
    }
}

impl<T> Deref for Undisclosed<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Undisclosed<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T> fmt::Debug for Undisclosed<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Undisclosed(..)")
    }
}
