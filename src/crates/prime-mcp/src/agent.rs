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
    /// Headers the endpoint needs besides the token. Most want none, and an
    /// empty list is the ordinary case; a service with its own convention (a
    /// project header, a region) is described by adding one.
    pub headers: Vec<(String, String)>,
}

impl Endpoint {
    /// What a provider needs: an OpenAI-compatible URL, a model, and a key.
    ///
    /// There was once a keyless constructor here, for a provider's free tier.
    /// It stopped working: that service now answers "Free models work in
    /// OpenCode; subscribe to OpenCode Go" to any client that is not its own.
    /// It is removed rather than left as a trap, because a key is now the
    /// price of an AI editor that answers - and the app asks for one once, in
    /// its own words, instead of sending a request that cannot succeed.
    pub fn new(url: &str, model: &str, key: &str) -> Self {
        Self {
            url: url.to_owned(),
            model: model.to_owned(),
            key: key.to_owned(),
            headers: Vec::new(),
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
    let mut request = ureq::get(&url)
        .timeout(Duration::from_secs(15))
        .set("User-Agent", "PRIME-CRAFT");
    // A catalog that has a key may still refuse to be listed without it.
    if !endpoint.key.trim().is_empty() {
        request = request.set("Authorization", &format!("Bearer {}", endpoint.key));
    }
    let reply = request.call();
    let body = match reply.map(|response| read_body(response)) {
        Ok(Ok(body)) => body,
        _ => return Vec::new(),
    };
    free_ids(&body)
}

/// The ids of the models in a `/models` answer that cost nothing to ask.
///
/// Free model ids rotate: one is retired and the next takes its place, and a
/// request naming the retired one is refused with "Model is unavailable" - a
/// 400 that looks like a malformed request and is nothing of the sort. Asking
/// the endpoint what it has, instead of trusting a name written into the app,
/// is what stops a release from going dead when a provider retires a model.
/// An endpoint whose catalog is free but whose entries are not flagged (a
/// hosted catalog like Cloudflare's) lists everything it has, so all of it is
/// taken: there, "no flag" means "no charge to try", not "unknown".
fn free_ids(body: &str) -> Vec<String> {
    let value: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let entries = match value.get("data").and_then(Value::as_array) {
        Some(entries) => entries,
        None => return Vec::new(),
    };
    // Whether any entry is flagged at all decides how to read the list: a
    // catalog that flags some entries is a shared one, and only the flagged
    // ones are free.
    let flags_anything = entries
        .iter()
        .any(|entry| entry.get("free").and_then(Value::as_bool).is_some());
    entries
        .iter()
        .filter(|entry| {
            if !flags_anything {
                return true;
            }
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
    /// How many rounds it took, and the largest request that was sent. Said
    /// rather than guessed at: a request that grows until a server refuses it
    /// is a size problem, and a size is something a person can report.
    pub rounds: usize,
    /// The largest request body sent, in bytes.
    pub largest_request: usize,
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

    let functions = functions();
    let mut tools = functions.clone();
    // The command lists already sent this prompt, in order: the model's next
    // round is told to continue from them instead of repeating them.
    let mut trimmed: Vec<Value> = Vec::new();
    let mut applied = 0;
    let mut rounds = 0;
    let mut largest_request = 0;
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
        rounds += 1;
        let reply = match send(endpoint, &messages, &tools, &model, &mut largest_request) {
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
                rounds,
                largest_request,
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
                tools::READ_TOOL => {
                    let asked = call
                        .get("function")
                        .and_then(|function| function.get("arguments"))
                        .and_then(Value::as_str)
                        .and_then(|arguments| serde_json::from_str::<Value>(arguments).ok())
                        .and_then(|arguments| arguments.get("clips").and_then(Value::as_u64))
                        .unwrap_or(0) as usize;
                    (only_first(project.read(), asked), 0)
                }
                // The applied list is already here: this only says which of it
                // the model should not repeat.
                tools::APPLIED_TOOL => (
                    json!({ "applied": trimmed.last().cloned().unwrap_or(Value::Null) }),
                    0,
                ),
                other => (json!({ "error": format!("there is no tool {other}") }), 0),
            };
            applied += changed;
            messages.push(json!({
                "role": "tool",
                "tool_call_id": id,
                "content": result.to_string(),
            }));
            // Every command list is kept and appended, never re-sent: the
            // largest thing in a request is what was already appended, and
            // re-sending it is how a request grows until a server refuses it.
            trimmed.push(json!({ "commands": arguments }));
        }
        // A request has a size the server will not go past, and an edit's
        // commands are the bulk of it. So each round carries only what the next
        // one needs: read the timeline once, then edit; once commands have been
        // sent, the tool that appends to them is no longer offered.
        tools = next_tools(&trimmed, &functions);
        if trimmed.len() > MAX_ROUNDS_SENT {
            trimmed.drain(..trimmed.len() - MAX_ROUNDS_SENT);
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
        "inputSchema": {
            "type": "object",
            "properties": {
                // A project with many clips reads back long, and that read is
                // re-sent with every round after it. Asking for fewer is what
                // keeps a big project's request inside a server's limit; zero
                // means the whole timeline.
                "clips": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "How many clips to return, from the first. Omit for all.",
                },
            },
        },
    })
}

/// A timeline read, narrowed to the first `clips` clips when a model asked for
/// fewer than all of them.
///
/// The narrowing is by clip and nothing else: the answer keeps every other
/// field it came with, so a model that asked for twelve clips still sees the
/// document's shape, its settings and how many there really are.
fn only_first(read: Value, clips: usize) -> Value {
    if clips == 0 {
        return read;
    }
    let mut read = read;
    let key = ["clips", "items", "timeline"]
        .into_iter()
        .find(|key| read.get(key).map(Value::is_array).unwrap_or(false));
    let Some(key) = key else { return read };
    if let Some(list) = read.get_mut(key).and_then(Value::as_array_mut) {
        list.truncate(clips);
    }
    read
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
    largest_request: &mut usize,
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
    // What the server will be asked to accept, kept so a "too large" can be
    // reported as a number instead of a guess.
    *largest_request = (*largest_request).max(request_body.len());
    let response = match request.send_string(&request_body) {
        Ok(response) => response,
        // A refused request carries the reason in its body, and without it
        // "400" is a number nobody can act on - not the person using the app,
        // and not whoever is reading the report. An HTTP error is a Response
        // in ureq, not a transport failure, so its body is read here too.
        Err(ureq::Error::Status(code, response)) => {
            let detail = read_body(response).map_or_else(
                |_| format!("the model's server answered {code}, and said nothing else"),
                |text| diagnose(code, &text, request_body.len()),
            );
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

/// How many rounds of applied commands travel with the next request.
///
/// One: the last round is what the next edit continues from. The rounds before
/// it are already reflected in the timeline the model read, and carrying them
/// is how a long prompt grows a request a server refuses.
const MAX_ROUNDS_SENT: usize = 1;

/// The tools one round needs, given the commands already applied.
///
/// The first round gets both: the model reads the timeline and may edit in the
/// same answer. Once commands have been sent, the tool that appends to them is
/// not offered again - the next edit is a fresh list, and repeating what was
/// already applied is the one thing that must not happen.
fn next_tools(applied: &[Value], functions: &Value) -> Value {
    if applied.is_empty() {
        return functions.clone();
    }
    functions
        .as_array()
        .map(|tools| {
            Value::Array(
                tools
                    .iter()
                    .filter(|tool| {
                        tool.get("function")
                            .and_then(|function| function.get("name"))
                            .and_then(Value::as_str)
                            != Some(tools::EDIT_TOOL)
                    })
                    .cloned()
                    .collect(),
            )
        })
        .unwrap_or_else(|| functions.clone())
}

/// What the wire sees for one tool: the OpenAI function shape, built from the
/// function itself.
fn as_function(function: Value) -> Value {
    json!({ "type": "function", "function": function })
}

/// The tools as the request carries them: the OpenAI wire shape, where each
/// entry is `{"type":"function","function":{"name":…}}`.
///
/// Sending the function alone - name, description and schema at the top level -
/// is refused by every strict implementation with
/// "'tools.0.type': property 'type' is missing", which is a 400 that says
/// nothing about the edit the person asked for.
fn functions() -> Value {
    json!([
        as_function(tools::edit_tool()),
        as_function(read_tool()),
        as_function(applied_tool()),
    ])
}

/// The tool that says what is already applied, without re-sending it.
fn applied_tool() -> Value {
    json!({
        "name": tools::APPLIED_TOOL,
        "description": "The commands already applied in this prompt, as a short note. \
                        Call this instead of repeating them: they are on the timeline \
                        already, and asking for them again would apply them twice.",
        "inputSchema": tools::applied_commands_schema(),
    })
}

/// The models to try, best first, for this endpoint.
///
/// The named one is tried first: a person who set a model means it. The
/// fallbacks are a provider's own list of what it has, and only two kinds of
/// endpoint get one: an endpoint with no key (its free list is all there is)
/// and a catalog that is free by nature, where a retired model is a stale id
/// rather than a bill.
fn candidates(endpoint: &Endpoint) -> Vec<String> {
    let mut models = vec![endpoint.model.clone()];
    if endpoint.key.trim().is_empty() || catalog_is_free(endpoint) {
        for model in free_models(endpoint) {
            if !models.contains(&model) {
                models.push(model);
            }
        }
    }
    let mut models = without_repeats(models);
    // `run` pops from the end, so the best has to be last.
    models.reverse();
    models
}

/// A hosted catalog that charges nothing per model: the provider's own list is
/// as good a fallback as a keyless free tier's, because every entry on it is
/// answered within the same daily allowance.
fn catalog_is_free(endpoint: &Endpoint) -> bool {
    let url = endpoint.url.to_lowercase();
    url.contains("/accounts/") && url.contains("/ai/v1/")
}

/// Drops a name that is another model's name with a fragment of it repeated.
///
/// A provider's catalog can list "@cf/meta/llama-3.3-70b-instruct-fp8-fast"
/// next to "…-fp8-fast-fp8-fast": the second is the first with its own tail
/// appended, and nothing answers at that address. Trying it costs the retry
/// that was meant to save the prompt.
///
/// The test is narrow on purpose - the extra part must repeat something the
/// name already contains. Two real models whose names merely start alike
/// ("llama-3.3" and "llama-3.3-70b") are both kept, because "70b" is not part
/// of the first name.
fn without_repeats(models: Vec<String>) -> Vec<String> {
    let lower: Vec<String> = models.iter().map(|model| model.to_lowercase()).collect();
    let mut kept = Vec::with_capacity(models.len());
    for (model, name) in models.into_iter().zip(lower.iter()) {
        let repeats_itself = lower.iter().any(|other| {
            other.len() < name.len()
                && name.starts_with(other.as_str())
                && {
                    let added = name[other.len()..].trim_start_matches('-');
                    !added.is_empty() && other.contains(added)
                }
        });
        if !repeats_itself {
            kept.push(model);
        }
    }
    kept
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
        // 403 is also what a provider answers when a model is outside the free
        // allowance (Cloudflare: "requires Workers Paid"), so the advice is not
        // "the key is wrong" on its own.
        401 | 403 => format!(
            "the model's server refused this request ({}): {reason}. Check the key in the AI \
             Editor - a freshly made key is the usual cause - and, for Cloudflare, the \
             account id as well. If the provider says the model needs a paid plan, pick \
             another provider.",
            code
        ),
        404 => format!(
            "there is nothing at that address (404): {reason}. Check the endpoint's URL and the \
             model's name."
        ),
        413 => format!("the request was too large (413): {reason}"),
        // 429 is a free allowance reached: it refills on its own, so the
        // useful answer is when, or which other provider to use meanwhile.
        429 => format!(
            "the provider's free allowance is used up for now (429): {reason}. It refills on \
             its own - Cloudflare's at midnight UTC - or pick another provider in the AI Editor."
        ),
        _ => format!("the model's server answered {code}: {reason}"),
    }
}

/// The sentence inside an OpenAI-style error body, which is where a service
/// says what it actually objected to.
fn error_message(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    // Cloudflare's REST envelope: {"errors": [{"message": "..."}], "success": false}
    if let Some(message) = value
        .get("errors")
        .and_then(Value::as_array)
        .and_then(|errors| errors.first())
        .and_then(|entry| entry.get("message"))
        .and_then(Value::as_str)
    {
        return Some(message.trim().to_owned());
    }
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

/// [`functions`], for the tests.
#[cfg(test)]
pub(crate) fn tools_for_test() -> Value {
    functions()
}

/// [`only_first`], for the tests.
#[cfg(test)]
pub(crate) fn only_first_for_test(read: Value, clips: usize) -> Value {
    only_first(read, clips)
}

/// [`next_tools`], for the tests.
#[cfg(test)]
pub(crate) fn next_tools_for_test(applied: &[Value]) -> Value {
    next_tools(applied, &functions())
}

/// [`without_repeats`], for the tests.
#[cfg(test)]
pub(crate) fn without_repeats_for_test(models: Vec<String>) -> Vec<String> {
    without_repeats(models)
}

/// [`catalog_is_free`], for the tests.
#[cfg(test)]
pub(crate) fn catalog_is_free_for_test(endpoint: &Endpoint) -> bool {
    catalog_is_free(endpoint)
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
