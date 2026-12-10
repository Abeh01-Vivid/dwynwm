//! DwynWM: a lightweight Wayland tiling compositor.
//!
//! The library crate exists so window management, layout, and configuration
//! logic can be tested without starting a compositor or a Smithay backend.

pub mod backend;
pub mod cli;
pub mod input;
pub mod state;
pub mod wayland;
