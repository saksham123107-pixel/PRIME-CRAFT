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

/// Where the model is.
///
/// A key is required: the one keyless endpoint this app used to rely on now
/// refuses requests from outside its own client, so there is nothing left to
/// fall back to silently. The app asks for the key once, in its own words, and
/// everything else about an AI edit is unchanged.
#[derive(uniffi::Record, Clone, Debug, Default)]
pub struct AiSettings {
    /// An OpenAI-compatible chat endpoint. Empty means [DEFAULT_URL].
    pub url: String,
    /// The model's id at that endpoint. Empty means [DEFAULT_MODEL].
    pub model: String,
    /// The bearer token. Without one there is no model to ask.
    pub key: String,
    /// A second identifier some providers put *in the URL* rather than in a
    /// header. Cloudflare is the one that made this necessary: its endpoint is
    /// `/accounts/{account id}/ai/v1/chat/completions`, so a URL and a token
    /// alone cannot address a model there. Empty for every other provider.
    pub account: String,
}

/// The model asked for when nobody has picked one.
///
/// Groq's fast free-tier model: the provider that answers a phone for nothing
/// with nothing but a key. The free tier this app used to default to now
/// refuses outside clients outright ("Free models work in OpenCode; subscribe
/// to OpenCode Go"), so a default that needs a key is the honest one - and the
/// app asks for the key once, in its own words, rather than failing at the
/// first prompt with a provider's sales page.
pub const DEFAULT_MODEL: &str = "llama-3.3-70b-versatile";

/// The endpoint the default model belongs to.
pub const DEFAULT_URL: &str = "https://api.groq.com/openai/v1/chat/completions";

/// The services a person is most likely to have, so the sheet can offer them
/// by name instead of asking for a URL. Each is OpenAI-compatible, so nothing
/// else in the app changes: the choice only fills in a URL and a model.
pub const PROVIDERS: &[(&str, &str, &str, &str)] = &[
    ("Groq", "https://api.groq.com/openai/v1/chat/completions", "llama-3.3-70b-versatile", ""),
    (
        "OpenRouter",
        "https://openrouter.ai/api/v1/chat/completions",
        "meta-llama/llama-3.3-70b-instruct:free",
        "",
    ),
    ("OpenAI", "https://api.openai.com/v1/chat/completions", "gpt-4o-mini", ""),
    (
        "Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        "gemini-2.0-flash",
        "",
    ),
    (
        // 10,000 neurons a day at no charge, shared by the models Workers Free
        // may use, and the allowance is per account - a phone can use it. The
        // model is one Cloudflare lists for the free plan and documents
        // function calling for, which is what this app needs: a model that
        // cannot call a tool cannot edit a video.
        //
        // Its OpenAI-compatible surface, not the older `/ai/run/<model>` one,
        // so the model goes in the body.
        "Cloudflare",
        "https://api.cloudflare.com/client/v4/accounts/{account}/ai/v1/chat/completions",
        "@cf/openai/gpt-oss-120b",
        "your account id, from the Workers AI page",
    ),
];

/// Where a provider's account id goes when the provider's URL has a slot for
/// it. Any other URL is used as typed, which keeps a plain endpoint simple.
const ACCOUNT_SLOT: &str = "{account}";

/// What is missing before a prompt can be sent, in words the sheet can show.
///
/// Saying it here is better than a provider's refusal arriving a minute later:
/// the person learns what to do instead of reading a sales page.
pub fn missing_key_message(settings: &AiSettings) -> Option<&'static str> {
    // The account-id check comes first: with Cloudflare picked and no id, the
    // key is not what is missing, and naming the wrong field sends the person
    // back to the sheet twice.
    let url = if settings.url.trim().is_empty() {
        DEFAULT_URL
    } else {
        settings.url.trim()
    };
    if url.contains(ACCOUNT_SLOT) && settings.account.trim().is_empty() {
        return Some(
            "Cloudflare's endpoint needs your account id as well as its token. Open Change \
             the model, paste both, and try again - the id is on the Workers AI page.",
        );
    }
    if settings.key.trim().is_empty() {
        Some(
            "The AI needs a key. Open Change the model, pick a provider (Groq is free), \
             paste its key, and try again.",
        )
    } else {
        None
    }
}

impl AiSettings {
    /// The endpoint these settings describe: the named one, or the default.
    fn endpoint(&self) -> prime_mcp::Endpoint {
        let model = if self.model.trim().is_empty() {
            DEFAULT_MODEL.to_owned()
        } else {
            self.model.trim().to_owned()
        };
        let url = if self.url.trim().is_empty() {
            DEFAULT_URL
        } else {
            self.url.trim()
        };
        // A URL with a slot in it is filled here, once, so the rest of the app
        // only ever sees a URL that can be posted to.
        let url = url.replace(ACCOUNT_SLOT, self.account.trim());
        prime_mcp::Endpoint {
            url: url.to_owned(),
            model,
            key: self.key.trim().to_owned(),
            headers: Vec::new(),
        }
    }
}

/// One provider's default, so the sheet can fill both fields at once.
#[uniffi::export]
pub fn provider_defaults(provider: String) -> Option<ProviderDefault> {
    PROVIDERS
        .iter()
        .find(|(name, _, _, _)| name.eq_ignore_ascii_case(provider.trim()))
        .map(|(name, url, model, account_hint)| ProviderDefault {
            name: (*name).to_owned(),
            url: (*url).to_owned(),
            model: (*model).to_owned(),
            account_hint: (*account_hint).to_owned(),
        })
}

/// A provider's name, endpoint and model, for a chooser in the app.
#[derive(uniffi::Record, Clone, Debug)]
pub struct ProviderDefault {
    pub name: String,
    pub url: String,
    pub model: String,
    /// What the account box is for, when the provider needs one; empty when
    /// it does not, which is the ordinary case.
    pub account_hint: String,
}

/// The providers the app offers by name, in the order it offers them.
#[uniffi::export]
pub fn providers() -> Vec<ProviderDefault> {
    PROVIDERS
        .iter()
        .map(|(name, url, model, account_hint)| ProviderDefault {
            name: (*name).to_owned(),
            url: (*url).to_owned(),
            model: (*model).to_owned(),
            account_hint: (*account_hint).to_owned(),
        })
        .collect()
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
    /// How many rounds it took, for the line under the answer.
    pub rounds: i32,
    /// The largest request sent, in bytes: the size a refusal would be about.
    pub largest_request: i32,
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
    // Refused here, before the network: a request that cannot succeed should
    // say what is missing rather than wait for a provider to say it worse.
    if let Some(problem) = missing_key_message(&settings) {
        return Err(MobileError::Failed(problem.to_owned()));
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
        rounds: outcome.rounds as i32,
        largest_request: outcome.largest_request as i32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cloudflare_url_is_filled_in_with_the_account_id() {
        // The slot is part of the offer, so the offer must be a URL that can be
        // posted to once the id is there - not an example that 404s.
        let cloudflare = provider_defaults("cloudflare".to_owned()).expect("offered by name");
        let settings = AiSettings {
            url: cloudflare.url,
            model: cloudflare.model,
            key: "token".to_owned(),
            account: "abc123".to_owned(),
        };
        let endpoint = settings.endpoint();
        assert!(endpoint.url.contains("accounts/abc123/ai"), "{}", endpoint.url);
        assert!(!endpoint.url.contains(ACCOUNT_SLOT));
        assert_eq!(endpoint.model, "@cf/openai/gpt-oss-120b");
    }

    #[test]
    fn a_missing_account_id_is_named_before_a_missing_key() {
        let cloudflare = provider_defaults("Cloudflare".to_owned()).expect("offered by name");
        let settings = AiSettings {
            url: cloudflare.url,
            model: cloudflare.model,
            key: "token".to_owned(),
            account: String::new(),
        };
        let said = missing_key_message(&settings).expect("refused before the network");
        assert!(said.contains("account id"), "{said}");
    }

    #[test]
    fn a_provider_without_an_account_box_is_not_asked_for_one() {
        let groq = provider_defaults("Groq".to_owned()).expect("offered by name");
        assert_eq!(groq.account_hint, "");
        let settings = AiSettings {
            url: groq.url,
            model: groq.model,
            key: "key".to_owned(),
            account: String::new(),
        };
        assert!(missing_key_message(&settings).is_none());
    }
}
