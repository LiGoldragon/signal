//! The shared Signal layer.
//!
//! Signal is the messaging layer: a message is an rkyv binary archive,
//! typed, portable, validated on receive, length-prefixed on the socket.
//! This crate owns the four pieces every component shares — the portable
//! [`Signal`] frame and its kinds, the wire framing that carries it, and
//! the cross-component taxonomy generated from `ethos/signal.ethos`, plus the
//! exchange layer that carries one exchange on each connection.
//!
//! Above the archive sits the exchange layer: every exchange is one
//! connection, dialed by the side that begins it, greeted once to settle the
//! contract by the digest of the wire it carries, and carrying one query. One
//! query and one response is an exchange that ends after one answer; a
//! subscription is an exchange that goes on answering. See [`exchange`] for
//! what the layer deliberately does not carry.
//!
//! A value kept in a file is a signal file: the digest of its type, then the
//! value as a frame, read only as that type. See [`signal_file`].
//!
//! A subscription's answers are the frames of a [`Stream`]: the state on
//! open, each change, the state anew after a lag, and how it ended. See
//! [`stream`] for their order.

// Generated code names Signal's items as `::signal::…` from every crate,
// this one included.
extern crate self as signal;

pub mod accord;
pub mod exchange;
pub mod frame;
pub mod generated;
pub mod portable;
pub mod signal_file;
pub mod stream;
pub mod taxonomy;

pub use accord::*;
pub use exchange::*;
pub use frame::*;
pub use generated::library::*;
pub use generated::signal::*;
pub use portable::*;
pub use signal_file::*;
pub use stream::*;
pub use taxonomy::*;

/// The authored Ethos source of the shared taxonomy.
pub const STANDARD_SIGNAL_SOURCE: &str = include_str!("../ethos/signal.ethos");
/// The Rust projection generated from [`STANDARD_SIGNAL_SOURCE`].
pub const STANDARD_SIGNAL_RUST: &str = include_str!("generated/signal.rs");
/// The authored Ethos source of the shared Library.
pub const STANDARD_LIBRARY_SOURCE: &str = include_str!("../ethos/library.ethos");
