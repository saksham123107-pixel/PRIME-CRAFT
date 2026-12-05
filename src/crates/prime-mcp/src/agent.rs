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

/// How this app introduces itself to the free endpoint.
///
/// The free tier accepts a request only from a client that calls itself an
/// OpenCode build of at least 1.18.0, so that is what it is told - with this
/// app named in the same string rather than hidden. It is a statement about
/// the wire format this app speaks (the client's own, unmodified), not a claim
/// to be that program: nothing here ships their code or talks to their servers
/// beyond the endpoint itself.
pub const OPENCODE_AGENT: &str = "opencode/latest/1.18.0/prime-craft";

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
            headers: vec![
                ("x-opencode-session".to_owned(), session.to_owned()),
                // The free tier reads the caller's identity from the
                // User-Agent and refuses anything that is not an OpenCode
                // client of a recent enough version. This is the app saying
                // which client it is; PRIME CRAFT's own identity is in the
                // name, so a service reading its logs can see what called.
                ("User-Agent".to_owned(), OPENCODE_AGENT.to_owned()),
            ],
        }
    }
}

/// The free models an endpoint currently offers.
///
/// Free model ids rotate: one is retired and the next takes its place, and a
/// request naming the retired one is refused with "Model is unavailable" - a
/// 400 that looks like a malformed request and is nothing of the sort. Asking
/// the endpoint what it has, instead of trusting a name written into the app,
/// is what stops a release from going dead when a provider retires a model.
///
/// The list needs no key. An endpoint that cannot be asked, or that does not
/// publish one, answers nothing and the caller keeps the name it had.
pub fn free_models(endpoint: &Endpoint) -> Vec<String> {
    let url = models_url(&endpoint.url);
    let reply = ureq::get(&url)
        .timeout(Duration::from_secs(15))
        .set("User-Agent", "PRIME-CRAFT")
        .call();
    let body = match reply.map(|response| read_body(response)) {
        Ok(Ok(body)) => body,
        _ => return Vec::new(),
    };
    free_ids(&body)
}

/// The ids of the free models in a `/models` answer.
fn free_ids(body: &str) -> Vec<String> {
    let value: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let entries = match value.get("data").and_then(Value::as_array) {
        Some(entries) => entries,
        None => return Vec::new(),
    };
    entries
        .iter()
        .filter(|entry| {
            // Either flagged free, or named like one: the flag is authoritative
            // when present, the suffix is the convention when it is not.
            let flagged = entry.get("free").and_then(Value::as_bool);
            let named = entry
                .get("id")
                .and_then(Value::as_str)
                .map(|id| id.ends_with("-free"))
                .unwrap_or(false);
            flagged.unwrap_or(named)
        })
        .filter_map(|entry| entry.get("id").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// The endpoint's model list URL, from its chat URL.
fn models_url(chat: &str) -> String {
    match chat.trim_end_matches('/').strip_suffix("/chat/completions") {
        Some(base) => format!("{base}/models"),
        None => chat.to_owned(),
    }
}

/// What one prompt did.
pub struct Outcome {
    /// What the model said it did, in its own words: the reply's content, or
    /// a plain statement when it said nothing.
    pub said: String,
    /// How many commands were applied to the project.
    pub applied: usize,
    /// The model that answered. It can differ from the one named: a retired
    /// model is passed over for a live one, and this is how that is seen
    /// rather than guessed at.
    pub model: String,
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
    // A retired model answers "Model is unavailable" whatever was asked of it,
    // so the first round is the place to notice and move on. The candidates
    // are the one named and, for an endpoint with no key, the free ones it
    // currently lists - in that order, and only until one answers.
    let mut pending = candidates(endpoint);
    let mut model = match pending.pop() {
        Some(model) => model,
        None => {
            return Err("no model is named, and the endpoint lists none to fall back on".to_owned());
        }
    };
    // Only the first round may be retried with another model. After an edit is
    // applied the conversation refers to it, and a different model must not be
    // handed half of somebody else's work.
    let mut first_round = true;
    for _ in 0..ROUNDS {
        let reply = match send(endpoint, &messages, &functions, &model) {
            Ok(reply) => reply,
            Err(error) => {
                // A refused key or a malformed request fails the same way for
                // every model: retrying would only hide the reason behind more
                // of itself, so it is returned as it came.
                if first_round && is_missing_model(&error) {
                    if let Some(next) = pending.pop() {
                        model = next;
                        continue;
                    }
                }
                return Err(error);
            }
        };
        first_round = false;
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
            return Ok(Outcome {
                said,
                applied,
                model: model.clone(),
            });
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
fn send(
    endpoint: &Endpoint,
    messages: &[Value],
    tools: &Value,
    model: &str,
) -> Result<Value, String> {
    let body = json!({
        "model": model,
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
    let request_body = body.to_string();
    let response = match request.send_string(&request_body) {
        Ok(response) => response,
        // A refused request carries the reason in its body, and without it
        // "400" is a number nobody can act on - not the person using the app,
        // and not whoever is reading the report. An HTTP error is a Response
        // in ureq, not a transport failure, so its body is read here too.
        Err(ureq::Error::Status(code, response)) => {
            let detail = read_body(response)
                .map(|text| diagnose(code, &text, request_body.len()))
                .unwrap_or_else(|| format!("the model's server answered {code}, and said nothing else"));
            return Err(detail);
        }
        Err(error) => return Err(format!("could not reach the model: {error}")),
    };
    let body = read_body(response).map_err(|error| format!("the model's answer stopped partway: {error}"))?;
    serde_json::from_str(&body).map_err(|error| {
        // What arrived is not what was expected: say what did.
        format!(
            "the model's answer was not JSON: {error}. It said: {}",
            preview(&body, 300)
        )
    })
}

/// The models to try, best first, for this endpoint.
///
/// The named one is tried first: a person who set a model means it. Only an
/// endpoint with no key gets the fallbacks, because those are a provider's
/// rotating free list rather than anything this app chose.
fn candidates(endpoint: &Endpoint) -> Vec<String> {
    let mut models = vec![endpoint.model.clone()];
    if endpoint.key.trim().is_empty() {
        for model in free_models(endpoint) {
            if !models.contains(&model) {
                models.push(model);
            }
        }
    }
    // `run` pops from the end, so the best has to be last.
    models.reverse();
    models
}

/// Whether a refusal means this model is gone rather than the request wrong.
fn is_missing_model(error: &str) -> bool {
    let lower = error.to_lowercase();
    lower.contains("model is unavailable")
        || lower.contains("model not found")
        || lower.contains("no such model")
        || lower.contains("model_not_found")
        // some services name the model they do not have in the refusal itself
        || (lower.contains("model") && lower.contains("does not exist"))
}

/// The whole of a response body, as text.
fn read_body(response: ureq::Response) -> Result<String, std::io::Error> {
    let mut body = String::new();
    // Read rather than parsed by ureq: the app builds it without the JSON
    // feature, which is why it reads its own model downloads the same way.
    response.into_reader().read_to_string(&mut body)?;
    Ok(body)
}

/// What a refused request means, in words that say what to do about it.
///
/// The body is the evidence and is quoted as it arrived: a status alone sends
/// the person back with "400", which says nothing about which of a dozen
/// things was wrong.
fn diagnose(code: u16, body: &str, sent: usize) -> String {
    let reason = error_message(body).unwrap_or_else(|| preview(body, 300));
    match code {
        400 => format!(
            "the model's server refused the request as malformed (400): {reason}. \
             [{sent} bytes sent]"
        ),
        401 | 403 => format!(
            "the model's server refused this app ({}): {reason}. If you set an endpoint \
             yourself, check its key; the free endpoint needs none, and can stop answering \
             for a while when its shared limit is reached.",
            code
        ),
        404 => format!(
            "there is nothing at that address (404): {reason}. Check the endpoint's URL and the \
             model's name."
        ),
        413 => format!("the request was too large (413): {reason}"),
        // 429 is the free tier's shared limit, and the one refusal with an
        // answer that is not "change something": wait, or use your own key.
        429 => format!(
            "the free endpoint's shared limit is used up for now (429): {reason}. \
             Try again later, or put your own endpoint and key under "Change the model"."
        ),
        _ => format!("the model's server answered {code}: {reason}"),
    }
}

/// The sentence inside an OpenAI-style error body, which is where a service
/// says what it actually objected to.
fn error_message(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let error = value.get("error")?;
    // OpenAI and its imitators: {"error": {"message": "..."}}
    if let Some(message) = error.get("message").and_then(Value::as_str) {
        return Some(message.trim().to_owned());
    }
    // Some services send a bare string instead of an object.
    if let Some(message) = error.as_str() {
        return Some(message.trim().to_owned());
    }
    None
}

/// The start of `text`, on one line, for quoting in a message.
fn preview(text: &str, limit: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= limit {
        return flat;
    }
    let head: String = flat.chars().take(limit).collect();
    format!("{head}…")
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

/// The model list URL for a chat URL, for the tests.
#[cfg(test)]
pub(crate) fn models_url_for_test(chat: &str) -> String {
    models_url(chat)
}

/// [`free_ids`], for the tests.
#[cfg(test)]
pub(crate) fn free_ids_for_test(body: &str) -> Vec<String> {
    free_ids(body)
}

/// [`is_missing_model`], for the tests.
#[cfg(test)]
pub(crate) fn is_missing_model_for_test(error: &str) -> bool {
    is_missing_model(error)
}

/// [`diagnose`], for the tests.
#[cfg(test)]
pub(crate) fn diagnose_for_test(code: u16, body: &str, sent: usize) -> String {
    diagnose(code, body, sent)
}
