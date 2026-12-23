//! Tauri commands: the only bridge between the React frontend and the Rust core.
//!
//! Every command returns live data from the [`Host`]. Nothing here fabricates
//! values: when the platform cannot provide something the corresponding field is
//! `None` and the UI renders it as unavailable.
//!
//! The commands are grouped by domain into one submodule per area. Every public
//! item is re-exported here, so call sites (and `generate_handler!`) keep using
//! the same `commands::<name>` paths as before.

mod app;
mod audio;
mod devices;
mod diagnostics;
mod hosting;
mod pairing;
mod peers;
mod profiles;
mod routing;
mod settings;
mod streams;

pub use self::app::*;
pub use self::audio::*;
pub use self::devices::*;
pub use self::diagnostics::*;
pub use self::hosting::*;
pub use self::pairing::*;
pub use self::peers::*;
pub use self::profiles::*;
pub use self::routing::*;
pub use self::settings::*;
pub use self::streams::*;

/// Convert any displayable error into the string form Tauri expects.
pub(crate) fn err_str(err: impl std::fmt::Display) -> String {
    err.to_string()
}
