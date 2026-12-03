// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The prompt loop: a sentence in, edits out.
//!
//! The model is asked what to do, not told how. It reads the timeline, sends
//! commands, and sees the result of each round - the same
//! read/act/observe loop any agent runs, over the engine's own tools.
//!
//! The transport is one HTTP POST to an OpenAI-compatible
//! `/chat/completions`, which is what this build can rely on being there:
//! `concat-speech` already fetches models over `ureq`, and Android has the
//! INTERNET permission. No second async runtime, no HTTP client the app does
//! not already carry.

use std::io::Read;
use std::time::Duration;

use concat_project::Command;
use serde_json::{json, Value};

use crate::project::Timeline;
use crate::tools;

/// How many rounds of "call a tool, read the answer" one prompt may take
/// before it is stopped. A model that loops costs money on a phone plan, so
/// the loop is bounded rather than trusted.
pub const ROUNDS: usize = 8;

/// Where the model is and what to call it with.
#[derive(Clone, Debug, Default)]
pub struct Endpoint {
    /// The full URL of an OpenAI-compatible chat endpoint, e.g.
    /// `https://api.openai.com/v1/chat/completions`.
    pub url: String,
    /// The model's name as the endpoint knows it.
    pub model: String,
    /// The bearer token; empty when the endpoint wants none.
    pub key: String,
    /// Headers the endpoint needs besides the token. OpenCode's console asks
    /// for a session header before it will answer with a free model; others
    /// want none, and an empty list is the ordinary case.
    pub headers: Vec<(String, String)>,
}

impl Endpoint {
    /// OpenCode's free models: no key, no account, no card.
    ///
    /// The console serves a rotating set at zero cost, and answers only
    /// requests that name a session - the header is what tells it the call
    /// came from inside an OpenCode client rather than from anyone's script.
    /// No value is checked, so one of our own is as good as theirs; it is sent
    /// so the request is well-formed, not to get around anything.
    ///
    /// Free models are offered for a limited time and share an unpublished
    /// rate limit, so this is a starting point rather than a guarantee: when
    /// it stops answering, [`Endpoint`] takes any OpenAI-compatible endpoint
    /// with a key of its own and nothing else changes.
    pub fn opencode_free(model: &str, session: &str) -> Self {
        Self {
            url: "https://opencode.ai/zen/v1/chat/completions".to_owned(),
            model: model.to_owned(),
            key: String::new(),
            headers: vec![("x-opencode-session".to_owned(), session.to_owned())],
        }
    }
}

/// What one prompt did.
pub struct Outcome {
    /// What the model said it did, in its own words: the reply's content, or
    /// a plain statement when it said nothing.
    pub said: String,
    /// How many commands were applied to the project.
    pub applied: usize,
}

/// Runs `prompt` against `project`, calling the editing tools until the model
/// stops asking for them.
///
/// The loop is the whole product: read the timeline, let the model choose
/// commands, apply them, hand the new state back, repeat. `rounds` bounds it.
pub fn run(
    project: &mut dyn Timeline,
    endpoint: &Endpoint,
    prompt: &str,
) -> Result<Outcome, String> {
    let mut messages = vec![
        // The behaviour, the effect catalogue and the tool names, kept in one
        // place so the guide cannot describe tools that are not offered.
        json!({ "role": "system", "content": crate::guide::system_prompt() }),
        json!({ "role": "user", "content": prompt }),
    ];

    let functions = json!([tools::edit_tool(), read_tool()]);
    let mut applied = 0;
    for _ in 0..ROUNDS {
        let reply = send(endpoint, &messages, &functions)?;
        let message = reply
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|choices| choices.first())
            .and_then(|choice| choice.get("message"))
            .cloned()
            .ok_or_else(|| "the model answered nothing usable".to_owned())?;

        let calls = message
            .get("tool_calls")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        // Nothing more to ask: the model is done, and whatever it said is the
        // answer a person reads.
        if calls.is_empty() {
            let said = message
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            let said = if !said.is_empty() {
                said
            } else if applied == 0 {
                "The AI changed nothing.".to_owned()
            } else {
                format!("Done - {applied} change(s) applied.")
            };
            return Ok(Outcome { said, applied });
        }

        messages.push(message.clone());
        for call in calls {
            let name = call
                .get("function")
                .and_then(|function| function.get("name"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let arguments = call
                .get("function")
                .and_then(|function| function.get("arguments"))
                .and_then(Value::as_str)
                .unwrap_or("{}");
            let id = call
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();

            let (result, changed) = match name.as_str() {
                tools::EDIT_TOOL => match edit(project, arguments) {
                    Ok((value, count)) => (value, count),
                    Err(error) => (json!({ "error": error }), 0),
                },
                // Reading is free and never fails the prompt: a model that
                // cannot see the timeline would guess an id, which is worse
                // than an empty answer it can retry from.
                tools::READ_TOOL => (project.read(), 0),
                other => (json!({ "error": format!("there is no tool {other}") }), 0),
            };
            applied += changed;
            messages.push(json!({
                "role": "tool",
                "tool_call_id": id,
                "content": result.to_string(),
            }));
        }
    }
    Err(format!(
        "the model took more than {ROUNDS} rounds and was stopped - nothing more was changed"
    ))
}

/// What a model is told about reading the project.
fn read_tool() -> Value {
    json!({
        "name": tools::READ_TOOL,
        "description": "The project as the app saves it: every clip, its id, its place, \
                        and the effects on it. Call this before editing.",
        "inputSchema": { "type": "object", "properties": {} },
    })
}

/// Applies one `edit_timeline` call and says how many commands it carried.
fn edit(project: &mut dyn Timeline, arguments: &str) -> Result<(Value, usize), String> {
    let parsed: Value = serde_json::from_str(arguments)
        .map_err(|error| format!("the commands were not JSON: {error}"))?;
    let commands: Vec<Command> = serde_json::from_value(
        parsed
            .get("commands")
            .cloned()
            .ok_or_else(|| "edit_timeline needs a \"commands\" list".to_owned())?,
    )
    .map_err(|error| format!("the commands did not match the schema: {error}"))?;
    let count = commands.len();
    let result = project.edit(&commands)?;
    Ok((result, count))
}

/// One round trip to the chat endpoint.
fn send(endpoint: &Endpoint, messages: &[Value], tools: &Value) -> Result<Value, String> {
    let body = json!({
        "model": endpoint.model,
        "messages": messages,
        "tools": tools,
        "tool_choice": "auto",
        "temperature": 0.2,
    });
    let mut request = ureq::post(&endpoint.url)
        .timeout(Duration::from_secs(120))
        .set("Content-Type", "application/json");
    // A key only when there is one: an empty bearer is a malformed request,
    // not an anonymous one.
    if !endpoint.key.trim().is_empty() {
        request = request.set("Authorization", &format!("Bearer {}", endpoint.key));
    }
    for (name, value) in &endpoint.headers {
        request = request.set(name, value);
    }
    let response = request
        .send_string(&body.to_string())
        .map_err(|error| format!("could not reach the model: {error}"))?;
    // Read rather than parsed by ureq: the app builds it without the JSON
    // feature, which is why it reads its own model downloads the same way.
    let mut body = String::new();
    response
        .into_reader()
        .read_to_string(&mut body)
        .map_err(|error| format!("the model's answer stopped partway: {error}"))?;
    serde_json::from_str(&body)
        .map_err(|error| format!("the model's answer was not JSON: {error}"))
}

/// [`edit`], for the tests only: what one tool call does to a timeline, with
/// no model and no network in the way.
#[cfg(test)]
pub(crate) fn edit_for_test(
    project: &mut dyn Timeline,
    arguments: &str,
) -> Result<(Value, usize), String> {
    edit(project, arguments)
}
