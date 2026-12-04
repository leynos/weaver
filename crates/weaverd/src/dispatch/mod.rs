//! JSONL request dispatch for daemon command handling.
//!
//! This module implements the request dispatch loop that reads `CommandRequest`
//! messages from connected clients, routes them to domain handlers, and streams
//! `DaemonMessage` responses back. The dispatcher integrates with the transport
//! layer via the `ConnectionHandler` trait.
//!
//! ## Protocol
//!
//! Clients send a single JSONL request line containing a `CommandRequest`:
//!
//! ```json
//! {"command":{"domain":"observe","operation":"get-definition"},"arguments":[]}
//! ```
//!
//! The daemon responds with zero or more `Stream` messages followed by a
//! terminal `Exit` message:
//!
//! ```json
//! {"kind":"stream","stream":"stderr","data":"observe get-definition: not yet implemented\n"}
//! {"kind":"exit","status":1}
//! ```
//!
//! ## Domain Routing
//!
//! Requests are routed by domain (`observe`, `act`, `verify`) and then by
//! operation within each domain. Unknown domains or operations result in
//! structured error responses.

pub mod act;
mod backend_manager;
mod errors;
mod filesystem;
mod handler;
pub mod observe;
mod request;
mod response;
mod router;
mod workspace;

#[doc(hidden)]
pub use self::backend_manager::BackendManager;
#[doc(hidden)]
pub use self::handler::DispatchConnectionHandler;
#[cfg(test)]
pub(crate) mod trace_capture;
#[cfg(test)]
pub(crate) use self::response::{UNKNOWN_OPERATION_TYPE, parse_stderr_json_payload};
#[cfg(feature = "test-support")]
pub(crate) use self::router::routing_catalogue;
