//! Reusable components of the faraday diagnostic TUI.
//!
//! The binary wires these into a terminal event loop; tests can drive
//! [`app::App`] against a mock transport or a real emulator PTY.

pub mod app;
pub mod panels;
pub mod ui;
pub mod widgets;
