/*!
As-built configuration data and decoders for Ford Fusion 2017 SEL.

This crate contains the known configuration blocks and bit mappings
for various Ford modules in the 2017 Fusion SEL. It provides semantic
interpretation of raw as-built data.

# Safety

The encoder operates on in-memory byte slices and never talks to a
vehicle. Callers are responsible for snapshots, preconditions, and
read-back verification.
*/

pub mod bcm;
pub mod ipc;
pub mod pcm;

pub mod catalog;
pub mod decoder;
pub mod encoder;
pub mod error;
pub mod field;
pub mod snapshot;
pub mod types;

pub use error::{Error, Result};
pub use types::*;
