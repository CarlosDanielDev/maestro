//! Interactive PRD screen (#321) — full implementation in this module.
//!
//! Sections rendered: Vision, Goals, Non-Goals, Current State,
//! Stakeholders, Timeline. Goals and Non-Goals are editable in-screen.
//! Current State is auto-populated from GitHub via `prd::sync`.

#![cfg_attr(not(test), deny(clippy::unwrap_used))]

pub mod chips;
pub mod doc_strip;
pub mod draw;
mod edit_row;
pub mod explore;
pub(crate) mod fit_hints;
pub mod health;
pub mod input;
#[cfg(test)]
mod input_mid_string_tests;
pub mod state;

#[allow(unused_imports)]
pub use state::{
    EditTarget, PrdAction, PrdPane, PrdSaveStatus, PrdScreen, PrdSection, PrdSyncStatus,
};
