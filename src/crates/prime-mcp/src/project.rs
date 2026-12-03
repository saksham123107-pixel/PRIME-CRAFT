// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A project being edited: opened, read, changed, saved.
//!
//! The same `Session` the app edits with, so a prompt changes the document
//! exactly as a finger would - through the same commands, the same undo
//! history, the same save. Nothing here has its own idea of what an edit is.

use concat_host::session::Session;
use concat_project::Command;
use serde_json::{json, Value};

/// An open project.
pub struct Project {
    session: Session,
}

impl Project {
    /// Opens the project at `path`.
    pub fn open(path: &str) -> Result<Self, String> {
        let info = concat_host::projects::open(path)?;
        let session = Session::open_info(&info)?;
        Ok(Self { session })
    }

    /// What is on the timeline, as a model needs it to name what it changes:
    /// the clips with their ids, their places, and the effects they carry.
    ///
    /// Ids are the contract. A model that guesses one gets an error rather
    /// than an edit in the wrong place, which is why this is the first thing
    /// it is asked to call.
    pub fn read(&self) -> Value {
        let document = self.session.document();
        let timeline = document
            .get("timelines")
            .and_then(Value::as_array)
            .and_then(|timelines| {
                let active = document
                    .get("activeTimelineId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                timelines
                    .iter()
                    .find(|timeline| {
                        timeline.get("id").and_then(Value::as_str) == Some(active)
                    })
                    .or_else(|| timelines.first())
            });
        // The document is the app's own: handed back whole rather than
        // summarised, so nothing a model needs is missing from it. It is the
        // same JSON the app saves and reads.
        json!({
            "timeline": timeline.cloned().unwrap_or(Value::Null),
            "canUndo": document.get("canUndo").cloned().unwrap_or(Value::Bool(false)),
        })
    }

    /// Applies every command in `commands` as one undo step and saves.
    ///
    /// Sent as one [`Command::Batch`], which is the engine's own way to make
    /// several changes one step - so undo takes back what the AI did as a
    /// whole rather than one command of it.
    pub fn edit(&mut self, commands: &[Command]) -> Result<Value, String> {
        if commands.is_empty() {
            return Err("no commands to apply".to_owned());
        }
        let before = self.read();
        let applied = commands.len();
        self.session
            .apply(Command::Batch {
                commands: commands.to_vec(),
            })
            .map_err(|error| error.to_string())?;
        self.save()?;
        Ok(json!({
            "applied": applied,
            "timeline": self.read(),
            "was": before,
        }))
    }

    /// Writes the project as it stands.
    pub fn save(&mut self) -> Result<(), String> {
        let path = self.session.path().to_owned();
        let document = self.session.document();
        concat_host::projects::save(&path, &document)
    }
}
