// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The AI editor, as the app calls it: one prompt, applied to the project
//! that is open, as one undo step.
//!
//! The work is [`prime_mcp`]'s; this is the bridge. A command the model sends
//! is applied to the session the editor is already showing - the same lock,
//! the same undo history, the same save - so the picture, the playhead and
//! undo all follow an AI edit exactly as they follow a finger. Nothing here
//! writes the project file a second time.
//!
//! It runs on a thread of its own: a model takes seconds to answer, and the
//! editor's own threads are making frames.

use std::sync::Arc;

use concat_project::Command;
use prime_mcp::Timeline;
use serde_json::Value;

use crate::session::MobileSession;
use crate::MobileError;

/// Where the model is. Empty fields fall back to the free endpoint, so a
/// person who has configured nothing still has an AI editor.
#[derive(uniffi::Record, Clone, Debug, Default)]
pub struct AiSettings {
    /// An OpenAI-compatible chat endpoint. Empty means OpenCode's free one.
    pub url: String,
    /// The model's id at that endpoint.
    pub model: String,
    /// The bearer token. Empty is a keyless endpoint.
    pub key: String,
}

/// The model the free endpoint is asked for when nobody has picked one. Free
/// models rotate; this is the one that has been offered longest.
pub const DEFAULT_MODEL: &str = "deepseek-v4-flash-free";

impl AiSettings {
    /// The endpoint these settings describe, defaulted to the free one.
    fn endpoint(&self) -> prime_mcp::Endpoint {
        let model = if self.model.trim().is_empty() {
            DEFAULT_MODEL.to_owned()
        } else {
            self.model.trim().to_owned()
        };
        if self.url.trim().is_empty() {
            // The free tier answers only requests that name a session, and a
            // fresh one per run keeps a run off a single crowded backend.
            let session = format!("prime-craft-{}", std::process::id());
            return prime_mcp::Endpoint::opencode_free(&model, &session);
        }
        prime_mcp::Endpoint {
            url: self.url.trim().to_owned(),
            model,
            key: self.key.trim().to_owned(),
            headers: Vec::new(),
        }
    }
}

/// What one prompt did, as the app shows it.
#[derive(uniffi::Record, Clone, Debug)]
pub struct AiReply {
    /// What the model said, in its own words: shown over the video.
    pub said: String,
    /// How many commands were applied. Zero means nothing changed.
    pub applied: i32,
    /// The timeline after the edit, for the app to draw.
    pub view: crate::session::TimelineView,
    /// The model that answered, which can differ from the one named when a
    /// retired model was passed over for a live one.
    pub model: String,
}

/// The open session, as the agent sees it.
struct OpenTimeline<'a> {
    session: &'a MobileSession,
}

impl Timeline for OpenTimeline<'_> {
    fn read(&self) -> Value {
        self.session.view_of_project()
    }

    fn edit(&mut self, commands: &[Command]) -> Result<Value, String> {
        self.session
            .apply_ai(commands)
            .map_err(|error| error.to_string())
    }
}

/// Runs `prompt` against the project the session has open, applying the
/// model's commands as one undo step.
///
/// Called from a worker thread: it reaches the network and may take a minute.
/// The session's lock is taken and released per command, as it is for any
/// edit, so frames keep drawing while the model thinks.
#[uniffi::export]
pub fn ai_edit(
    session: Arc<MobileSession>,
    settings: AiSettings,
    prompt: String,
) -> Result<AiReply, MobileError> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err(MobileError::Failed("type an edit first".to_owned()));
    }
    let endpoint = settings.endpoint();
    let mut timeline = OpenTimeline {
        session: &session,
    };
    let outcome = prime_mcp::run(&mut timeline, &endpoint, prompt)
        .map_err(|error| MobileError::Failed(format!("the AI could not finish: {error}")))?;
    Ok(AiReply {
        said: outcome.said,
        applied: outcome.applied as i32,
        view: session.view(),
        model: outcome.model,
    })
}
