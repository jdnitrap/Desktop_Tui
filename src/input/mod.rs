//! Input device management (keyboard, mouse, gpm)

#[cfg(feature = "gpm")]
pub mod gpm;

#[cfg(feature = "gpm")]
pub use gpm::{GpmMouse, GpmClick};
