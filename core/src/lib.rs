#![cfg_attr(not(test), no_std)]

//! Portable UniKern core.
//!
//! This crate contains host-independent policy and state machines. Browser,
//! simulator and native adapters own effects such as workers, storage,
//! display and hardware access, and call into this core through explicit
//! interfaces. Keeping the core pure is what makes unit tests, property
//! tests and later formal verification practical.

pub mod capabilities;
pub mod message;
pub mod module;
