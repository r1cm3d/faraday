//! Reusable components of the faraday OBD-II ECU emulator.
//!
//! The PTY server binary wires these together, but the same pieces can be
//! driven in-process by tests: build an [`handler::EcuHandler`] (or a bare
//! [`ecu::SimulatedEcu`]), feed it STN commands or CAN frames, and drain the
//! response queue.

pub mod config;
pub mod ecu;
pub mod handler;
