// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A project being edited: opened, read, changed, saved.
//!
//! The same `Editor` the app edits with, so a prompt changes the document
//! exactly as a finger would - the same commands, the same undo history, the
//! same `concat.json` on disk. Nothing here has its own idea of what an edit
//! is, and nothing here needs FFmpeg to find out: a project is JSON, and an
//! edit is a `Command`.

use std::path::{Path, PathBuf};

use concat_project::{Command, DocumentSettings, Editor};
use serde_json::{json, Value};

/// The manifest every project is, and the current name for it. A folder
/// written under an older name keeps it, so an edit must follow the name the
/// project has rather than assume this one.
const MANIFEST: &str = "concat.json";
const LEGACY_MANIFESTS: &[&str] = &["wolfcut.json"];

/// What the agent edits: a project, read and changed.
///
/// An interface rather than a concrete `Project` so the app can hand in its
/// own open session: a command then travels the path every other edit takes -
/// the same undo, the same revision, the same save - instead of a second
/// writer racing the first over one file.
pub trait Timeline {
    /// The project as it stands, whole.
    fn read(&self) -> Value;

    /// Applies `commands` as one undo step, and says what happened.
    fn edit(&mut self, commands: &[Command]) -> Result<Value, String>;
}

/// An open project.
pub struct Project {
    root: PathBuf,
    manifest: PathBuf,
    settings: DocumentSettings,
    editor: Editor,
}

impl Timeline for Project {
    fn read(&self) -> Value {
        Project::read(self)
    }

    fn edit(&mut self, commands: &[Command]) -> Result<Value, String> {
        Project::edit(self, commands)
    }
}

impl Project {
    /// Opens the project at `path`.
    pub fn open(path: &str) -> Result<Self, String> {
        let root = PathBuf::from(path);
        let manifest = manifest_path(&root);
        let document = match std::fs::read(&manifest) {
            Ok(bytes) => Some(
                serde_json::from_slice::<Value>(&bytes)
                    .map_err(|error| format!("{} is not a project: {error}", manifest.display()))?,
            ),
            // No document yet: a project made moments ago.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(format!("could not read {}: {error}", manifest.display()));
            }
        };
        let settings = settings_of(document.as_ref());
        let editor = match document.as_ref() {
            Some(document) => Editor::from_document(document).ok_or_else(|| {
                format!("{} holds a document this build cannot read", manifest.display())
            })?,
            None => Editor::with_video(settings.video()),
        };
        Ok(Self {
            root,
            manifest,
            settings,
            editor,
        })
    }

    /// What is on the timeline, as a model needs it to name what it changes:
    /// the clips with their ids, their places, and the effects they carry.
    ///
    /// Ids are the contract. A model that invents one gets an error rather
    /// than an edit in the wrong place, which is why reading is the first
    /// thing it is asked to do.
    pub fn read(&self) -> Value {
        // The document as the app saves it, whole rather than summarised:
        // anything left out of it is something a model cannot refer to.
        self.editor.to_document(&self.settings)
    }

    /// Applies every command in `commands` as one undo step and saves.
    ///
    /// Sent as one [`Command::Batch`], the engine's own way to make several
    /// changes one step - so undo takes back what the AI did as a whole
    /// rather than one command of it.
    pub fn edit(&mut self, commands: &[Command]) -> Result<Value, String> {
        if commands.is_empty() {
            return Err("no commands to apply".to_owned());
        }
        let applied = commands.len();
        let batch = Command::Batch {
            commands: commands.to_vec(),
        };
        self.editor
            .apply(batch)
            .map_err(|error| error.to_string())?;
        self.save()?;
        Ok(json!({ "applied": applied, "timeline": self.read() }))
    }

    /// Writes the project as it stands: the same `concat.json` the app reads,
    /// written whole so a half-written document is never what it finds.
    pub fn save(&mut self) -> Result<(), String> {
        let document = self.editor.to_document(&self.settings);
        let bytes = serde_json::to_vec_pretty(&document)
            .map_err(|error| format!("could not write the document: {error}"))?;
        let staging = self.manifest.with_extension("json.new");
        std::fs::write(&staging, &bytes)
            .map_err(|error| format!("could not write {}: {error}", staging.display()))?;
        std::fs::rename(&staging, &self.manifest)
            .map_err(|error| format!("could not replace {}: {error}", self.manifest.display()))
    }

    /// The folder the project lives in.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

/// The manifest this project uses: the current name, a legacy name if that is
/// what exists, the current name for a folder that has neither.
fn manifest_path(root: &Path) -> PathBuf {
    let current = root.join(MANIFEST);
    if current.is_file() {
        return current;
    }
    for legacy in LEGACY_MANIFESTS {
        let candidate = root.join(legacy);
        if candidate.is_file() {
            return candidate;
        }
    }
    current
}

/// A project's frame, rate and name, from its document; the app's defaults
/// for a project that has none yet.
fn settings_of(document: Option<&Value>) -> DocumentSettings {
    // The app's own defaults for a project that has no document yet: a
    // vertical 1080p at 30fps, which is what a phone project opens as.
    let mut settings = DocumentSettings {
        name: String::new(),
        width: 1080,
        height: 1920,
        rate_num: 30,
        rate_den: 1,
        canvas: concat_project::model::OPAQUE_BLACK,
    };
    let Some(video) = document.and_then(|document| document.get("video")) else {
        return settings;
    };
    if let Some(name) = document.and_then(|document| document.get("name")).and_then(Value::as_str) {
        settings.name = name.to_owned();
    }
    if let Some(width) = video.get("width").and_then(Value::as_u64) {
        settings.width = width as u32;
    }
    if let Some(height) = video.get("height").and_then(Value::as_u64) {
        settings.height = height as u32;
    }
    if let Some(num) = video.get("rate_num").and_then(Value::as_i64) {
        settings.rate_num = num;
    }
    if let Some(den) = video.get("rate_den").and_then(Value::as_i64) {
        settings.rate_den = den;
    }
    settings
}
