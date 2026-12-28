//! Cloudflare Worker entry points and the pure runtime state used by the
//! per-chat Durable Object.

pub mod model;
pub mod runtime;

#[cfg(target_arch = "wasm32")]
use getrandom as _;

#[cfg(target_arch = "wasm32")]
mod bot_api;
#[cfg(target_arch = "wasm32")]
mod languages;
#[cfg(target_arch = "wasm32")]
mod room;
#[cfg(target_arch = "wasm32")]
mod worker;

#[cfg(target_arch = "wasm32")]
pub use room::ChatRoom;
