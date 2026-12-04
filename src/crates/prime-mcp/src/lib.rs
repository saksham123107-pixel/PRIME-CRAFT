// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Editing a PRIME CRAFT project by prompt.
//!
//! The app can already do everything a person asks for through its commands.
//! This crate is what lets a model ask instead: the commands and the effect
//! catalogue described as tools ([`tools`]), a project changed through them
//! ([`project`]), and the loop that reads a sentence, calls them, and applies
//! what came back ([`agent`]).
//!
//! Nothing here decides what an edit is. It describes what the engine already
//! accepts and hands it the model's choices, so an AI edit and a finger edit
//! are the same edit - same commands, same undo, same saved document.

pub mod agent;
pub mod guide;
pub mod project;
pub mod tools;
pub mod update;

#[cfg(test)]
mod tests;

pub use agent::{Endpoint, Outcome, run};
pub use project::{Project, Timeline};
pub use update::{Notice, Release, download};
