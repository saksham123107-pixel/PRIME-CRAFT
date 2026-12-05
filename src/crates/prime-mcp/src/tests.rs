// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What the tools promise a model: the commands it is offered are the ones
//! the engine accepts, and every effect the app can draw is among them.

use super::*;

use concat_project::Command;
use serde_json::{json, Value};

/// The schema handed to a model is generated from `Command` itself. If a
/// command were renamed or lost its doc comment, a model would be told
/// something the engine does not accept - this fails instead.
#[test]
fn the_schema_is_the_engines_own_commands() {
    let schema = tools::command_schema();
    let text = schema.to_string();

    // Every command the engine has appears, spelled as it is applied. These
    // are the ones a prompt uses most; the check is that they come from the
    // type rather than a list kept here by hand.
    for op in [
        "trimClip",
        "updateClip",
        "addTextClip",
        "setClipKey",
        "setClipTransform",
        "splitClips",
        "removeClips",
        "addLayerClip",
    ] {
        assert!(
            text.contains(&format!("\"{op}\"")),
            "{op} is missing from the schema a model is given"
        );
    }
    // An array of commands, since one call carries a whole prompt's worth.
    assert_eq!(
        schema.get("type").and_then(|kind| kind.as_str()),
        Some("array")
    );
}

/// A command with knobs a model can fill is described from the command's own
/// doc comments, not from a parallel description that could drift.
#[test]
fn commands_carry_their_own_descriptions() {
    let text = tools::command_schema().to_string();
    assert!(
        text.contains("description"),
        "the schema has no descriptions for a model to read"
    );
}

/// Every effect the build can draw is offered, with its knobs. A package the
/// app gains is a knob a model can set without this crate changing.
#[test]
fn every_effect_the_app_can_draw_is_offered() {
    let catalogue = tools::effect_catalogue();
    let listed = catalogue.as_array().expect("a list of packages");
    assert!(!listed.is_empty(), "the catalogue came back empty");

    // The adjustment layer's package, which the whole preview saga turned on:
    // if a model cannot name it, it cannot apply it.
    let adjust = listed
        .iter()
        .find(|package| package["id"] == "concat.adjust")
        .expect("the adjustment layer's package");
    let params = adjust["params"].as_array().expect("its knobs");
    assert!(!params.is_empty(), "an adjustment layer with no knobs");
    assert!(
        params.iter().any(|knob| knob["key"] == "exposure"),
        "exposure is not offered as a knob"
    );
    // A knob a model is told the range of, so it does not invent one.
    assert!(
        params
            .iter()
            .all(|knob| knob.get("min").is_some() && knob.get("max").is_some()),
        "every knob says what it ranges over"
    );
}

/// The tool as it goes on the wire: `{"type":"function","function":{…}}`.
///
/// The function alone - name, description and schema at the top level - is what
/// an earlier build sent, and a strict server answers
/// "'tools.0.type': property 'type' is missing". So the wrapper is asserted
/// here rather than left to the provider to complain about.
#[test]
fn a_tool_is_wrapped_the_way_the_wire_expects() {
    let wire = agent::tools_for_test();
    assert_eq!(wire[0]["type"], "function");
    assert_eq!(wire[0]["function"]["name"], tools::EDIT_TOOL);
    assert_eq!(wire[1]["function"]["name"], tools::READ_TOOL);
    // The third one says what is already applied without re-sending it.
    assert_eq!(wire[2]["function"]["name"], tools::APPLIED_TOOL);
    // And the function keeps its own shape inside the wrapper.
    assert_eq!(
        wire[0]["function"]["inputSchema"]["properties"]["commands"]["type"],
        "array"
    );
    assert!(wire[0].get("inputSchema").is_none(), "the schema is inside the function");
}

/// The editing tool is one call carrying a list, which is what makes a
/// prompt one undo step.
#[test]
fn the_editing_tool_takes_a_list_of_commands() {
    let tool = tools::edit_tool();
    assert_eq!(tool["name"], tools::EDIT_TOOL);
    assert_eq!(
        tool["inputSchema"]["properties"]["commands"]["type"],
        "array"
    );
    assert_eq!(tool["inputSchema"]["required"][0], "commands");
}

/// A project opens, takes an edit the way a prompt would send it, and saves
/// the same `concat.json` the app reads back. This is the whole promise of
/// the crate in one test: the AI path and the finger path are one path.
#[test]
fn a_project_opens_takes_an_edit_and_saves() {
    let root = std::env::temp_dir().join(format!("prime-mcp-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("a project folder");

    // No document yet: a folder made moments ago.
    let mut project = project::Project::open(root.to_str().expect("a path")).expect("opens");
    // A track, added the way the app adds one, through a command.
    project
        .edit(&[Command::AddTrack { bottom: false }])
        .expect("adds a track");

    // The document on disk is what a model is shown and what the app reads.
    let saved = std::fs::read_to_string(root.join("concat.json")).expect("wrote the document");
    let document: Value = serde_json::from_str(&saved).expect("it is JSON");
    assert!(
        document.get("timelines").is_some(),
        "the saved document has the timeline the app opens"
    );
    assert_eq!(
        project.read()["timelines"]
            .as_array()
            .map(|timelines| timelines.len()),
        Some(1),
        "one timeline"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// A prompt with nothing in it is refused rather than saved as a no-op: an
/// empty edit that still rewrites the project is a change nobody asked for.
#[test]
fn an_empty_edit_is_refused() {
    let root = std::env::temp_dir().join(format!("prime-mcp-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("a folder");
    let mut project = project::Project::open(root.to_str().expect("a path")).expect("opens");
    assert!(project.edit(&[]).is_err());
    let _ = std::fs::remove_dir_all(&root);
}

/// The guide names the tools the model is actually given. A rename that
/// reached one but not the other would leave the model told about a tool it
/// does not have.
#[test]
fn the_guide_names_the_tools_that_exist() {
    let system = guide::system_prompt();
    assert!(system.contains(tools::EDIT_TOOL), "the guide never names the editing tool");
    assert!(system.contains(tools::READ_TOOL), "the guide never names the reading tool");
    // And the tools are the ones offered, under the same names.
    assert_eq!(tools::edit_tool()["name"], tools::EDIT_TOOL);
}

/// The guide carries the effect catalogue, so a model reading the rules can
/// also read what it may apply - one prompt, not two.
#[test]
fn the_guide_carries_the_catalogue() {
    let system = guide::system_prompt();
    assert!(
        system.contains("concat.adjust"),
        "the guide does not list the adjustment layer's package"
    );
    assert!(system.contains("exposure"), "the guide does not list its knobs");
}

/// OpenCode's free tier answers only requests that name a session. The
/// endpoint carries that header and no bearer token - an empty one is a
/// malformed request rather than an anonymous one.
/// A key is required, and the endpoint is built from what was given.
///
/// The keyless default this crate shipped is gone: that service now refuses
/// outside clients. What is tested here is that a described endpoint carries
/// exactly what a provider needs, and nothing that pretends otherwise.
#[test]
fn an_endpoint_is_what_a_provider_needs() {
    let endpoint = agent::Endpoint::new(
        "https://api.groq.com/openai/v1/chat/completions",
        "llama-3.3-70b-versatile",
        "gsk_test",
    );
    assert_eq!(endpoint.model, "llama-3.3-70b-versatile");
    assert_eq!(endpoint.key, "gsk_test");
    assert!(endpoint.url.starts_with("https://api.groq.com/"), "{}", endpoint.url);
    assert!(endpoint.headers.is_empty(), "an ordinary provider needs no extra header");

    // The model list comes from the same base, so one URL configures both.
    assert_eq!(
        agent::models_url_for_test(&endpoint.url),
        "https://api.groq.com/openai/v1/models"
    );
}

/// A stand-in for what the agent edits, so the loop can be driven without a
/// network or a second project file.
struct Recording {
    /// Every call the loop made, in order.
    calls: std::cell::RefCell<Vec<Vec<Command>>>,
    /// What `read` answers with.
    document: Value,
}

impl project::Timeline for Recording {
    fn read(&self) -> Value {
        self.document.clone()
    }

    fn edit(&mut self, commands: &[Command]) -> Result<Value, String> {
        if commands.is_empty() {
            // What the session does: an empty edit is refused, not recorded.
            return Err("no commands to apply".to_owned());
        }
        self.calls.borrow_mut().push(commands.to_vec());
        Ok(serde_json::json!({ "applied": commands.len(), "timeline": self.document }))
    }
}

/// An empty `edit_timeline` never becomes an undo step. The app shows undo by
/// a name, and a step that changed nothing is a name a person cannot use.
#[test]
fn an_empty_edit_call_changes_nothing() {
    let mut recording = Recording {
        calls: std::cell::RefCell::new(Vec::new()),
        document: serde_json::json!({ "timelines": [] }),
    };
    // The refusal travels back to the model as the tool's result, and nothing
    // is recorded: the loop must not turn it into an applied change.
    let refused = crate::agent::edit_for_test(&mut recording, "{\"commands\": []}");
    assert!(refused.is_err(), "an empty list is refused");
    assert!(
        recording.calls.borrow().is_empty(),
        "the empty edit never reached the timeline"
    );
}

/// The version code is what Android compares, so it must be the build's own
/// arithmetic: `gradle.properties` says `0.0.8-beta` is `801`, and an update
/// check that disagreed would offer 0.0.8 to a phone already running it.
#[test]
fn the_version_code_is_the_builds_own() {
    assert_eq!(update::version_code("0.0.8-beta"), Some(801));
    assert_eq!(update::version_code("v0.0.8-beta"), Some(801));
    assert_eq!(update::version_code("0.0.7-beta"), Some(701));
    // a plain release sorts above every pre-release of the same version
    assert_eq!(update::version_code("0.0.8"), Some(899));
    assert_eq!(update::version_code("0.1.0-beta"), Some(10001));
    assert_eq!(update::version_code("1.0.0"), Some(1000099));
    // the second pre-release is newer than the first
    assert!(update::version_code("0.0.8-beta.2") > update::version_code("0.0.8-beta"));
    // anything that is not a version is not an update
    assert_eq!(update::version_code("latest"), None);
    assert_eq!(update::version_code("0.0"), None);
    assert_eq!(update::version_code("0.0.100"), None);
}

/// A phone must be offered the APK it can actually install: the build stamps
/// the ABI into the version code's last digit, and installing the other
/// architecture fails at the package manager, after a 90 MB download.
#[test]
fn the_apk_offered_is_the_one_the_phone_can_install() {
    // what a 0.0.8-beta arm64 build reports
    assert_eq!(update::abi_of(8012), Some("arm64-v8a"));
    assert_eq!(update::abi_of(8011), Some("armeabi-v7a"));
    // a multi-ABI build says nothing, and the caller must choose instead
    assert_eq!(update::abi_of(8010), None);
    assert_eq!(
        update::apk_name("v0.0.8-beta", "arm64-v8a"),
        "prime-craft-v0.0.8-beta-arm64-v8a.apk"
    );
}

/// The one thing an update check must never do: offer a version the phone
/// already has, or one older than it.
#[test]
fn only_a_newer_version_is_offered() {
    // running 0.0.7-beta arm64 (7012), 0.0.8-beta is newer
    let offer = update::newer("v0.0.8-beta", 7012, "arm64-v8a").expect("a newer version");
    assert_eq!(offer.name, "0.0.8-beta");
    assert_eq!(offer.code, 8012);
    assert!(offer.apk.ends_with("/v0.0.8-beta/prime-craft-v0.0.8-beta-arm64-v8a.apk"));
    assert!(offer.apk.starts_with("https://github.com/saksham123107-pixel/PRIME-CRAFT/"));

    // the same version, and an older one, are not updates
    assert!(update::newer("v0.0.8-beta", 8012, "arm64-v8a").is_none());
    assert!(update::newer("v0.0.7-beta", 8012, "arm64-v8a").is_none());
    // a release whose name is not a version is ignored rather than shown
    assert!(update::newer("nightly", 8012, "arm64-v8a").is_none());
}

/// The asset list decides the link and the size: a release whose assets are
/// named differently from the tag must not produce a dead download.
#[test]
fn the_download_comes_from_the_release_itself() {
    let body = r#"{
        "tag_name": "v0.0.8-beta",
        "body": "The AI editor.",
        "assets": [
            {"name": "prime-craft-v0.0.8-beta-arm64-v8a.apk",
             "browser_download_url": "https://example.test/arm64.apk", "size": 97623040},
            {"name": "prime-craft-v0.0.8-beta-armeabi-v7a.apk",
             "browser_download_url": "https://example.test/arm32.apk", "size": 82411520}
        ]
    }"#;
    let arm64 = update::read_reply(body, 7012, "arm64-v8a").expect("an update");
    assert_eq!(arm64.apk, "https://example.test/arm64.apk");
    assert_eq!(arm64.size, 97_623_040);
    assert_eq!(arm64.notes, "The AI editor.");

    let arm32 = update::read_reply(body, 7011, "armeabi-v7a").expect("an update");
    assert_eq!(arm32.apk, "https://example.test/arm32.apk");
    assert_eq!(arm32.code, 8011);

    // nothing newer means nothing to show
    assert!(update::read_reply(body, 8012, "arm64-v8a").is_none());
}

/// A download that cannot start leaves nothing behind, and says why: a
/// half-written APK in the cache is worse than no APK.
#[test]
fn a_failed_download_leaves_no_file() {
    let dir = std::env::temp_dir().join(format!("prime-mcp-dl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join("update.apk");
    // A URL that cannot resolve: the call fails before anything is written.
    let refused = update::download("https://127.0.0.1:1/none.apk", path.to_str().expect("a path"));
    assert!(refused.is_err(), "a download that cannot start is an error");
    assert!(!path.exists(), "no APK was left for an installer to find");
    assert!(
        !path.with_extension("apk.part").exists(),
        "no partial file was left behind"
    );
    let _ = std::fs::remove_dir_all(&dir);
}


/// A notice is shown once. The id is what makes that true, so a notice with no
/// id is dropped rather than shown on every open forever.
#[test]
fn a_notice_is_shown_once_and_needs_an_id() {
    let file = r#"{"notices": [
        {"id": "n2", "title": "Second", "body": "newer"},
        {"id": "n1", "title": "First", "body": "older"},
        {"title": "No id", "body": "cannot be remembered"},
        {"id": "n2", "title": "Second again", "body": "a duplicate id"},
        {"id": "empty"}
    ]}"#;
    let notices = update::read_notices(file);
    let ids: Vec<&str> = notices.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids, vec!["n2", "n1"], "order kept, no-id and duplicate dropped, empty body dropped");

    // nothing seen yet: the newest
    assert_eq!(update::next_notice(&notices, &[]).map(|n| n.id), Some("n2".to_owned()));
    // the newest has been seen: the next one, not the newest again
    assert_eq!(
        update::next_notice(&notices, &["n2".to_owned()]).map(|n| n.id),
        Some("n1".to_owned())
    );
    // everything seen: nothing to show
    assert!(update::next_notice(&notices, &["n2".to_owned(), "n1".to_owned()]).is_none());
}

/// The file is edited by hand, so a mistake in it must mean "no notices" and
/// not a crash - and a pasted essay must not become an undismissable screen.
#[test]
fn a_broken_or_endless_notice_file_is_harmless() {
    assert!(update::read_notices("{ not json").is_empty());
    assert!(update::read_notices(r#"{"wrong": []}"#).is_empty());
    assert!(update::read_notices(r#"{"notices": "not a list"}"#).is_empty());

    let long = "word ".repeat(400);
    let file = format!(r#"{{"notices": [{{"id": "long", "title": "T", "body": "{long}"}}]}}"#);
    let notices = update::read_notices(&file);
    assert_eq!(notices.len(), 1);
    let body = &notices[0].body;
    assert!(body.chars().count() <= 281, "cut to the limit, plus an ellipsis");
    assert!(body.ends_with('…'), "the cut is shown, not hidden");
    assert!(!body.starts_with(' ') && !body.ends_with(" …"), "cut on a word boundary");
}

/// The file that is actually published is readable, and every entry in it can
/// be sent.
///
/// It is edited by hand, by someone sending an announcement from a phone, so a
/// stray comma would go unnoticed until nobody received anything. This reads
/// the repository's own copy: a broken edit fails here instead.
#[test]
fn the_published_notices_file_is_readable() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../notices.json");
    let text = std::fs::read_to_string(&path).expect("notices.json is in the repository");
    assert!(!text.trim().is_empty(), "the file is not empty");

    // Every entry has to parse, not just some: read_notices drops what it
    // cannot read, so a dropped entry must not pass as fine.
    let raw: serde_json::Value = serde_json::from_str(&text).expect("the file is JSON");
    let listed = raw["notices"].as_array().expect("\"notices\" is a list");
    let read = update::read_notices(&text);
    assert_eq!(
        listed.len(),
        read.len(),
        "every entry in notices.json can be sent - one with no id or no words is dropped, \
         and a notice nobody receives is worse than none"
    );
    for notice in &read {
        assert!(!notice.id.is_empty());
        assert!(
            !notice.title.is_empty() || !notice.body.is_empty(),
            "a notice with no words is nothing to show"
        );
    }
}

/// The models URL is derived from the chat URL, so one setting points at both
/// halves of the endpoint - a person typing a base URL must not have to know
/// the second one.
#[test]
fn the_model_list_comes_from_the_chat_url() {
    let endpoint = Endpoint {
        url: "https://opencode.ai/zen/v1/chat/completions".to_owned(),
        model: "deepseek-v4-flash-free".to_owned(),
        key: String::new(),
        headers: Vec::new(),
    };
    assert_eq!(
        agent::models_url_for_test(&endpoint.url),
        "https://opencode.ai/zen/v1/models"
    );
}

/// Only free models are candidates for the fallback, and a model flagged as
/// free counts even when its id does not say so.
#[test]
fn the_free_models_are_read_from_the_list() {
    let body = r#"{"data": [
        {"id": "ling-3.0-flash-fin-free", "free": true},
        {"id": "muse-spark-1.3-contributor-free"},
        {"id": "gpt-5.2", "free": false},
        {"id": "claude-sonnet-5"}
    ]}"#;
    assert_eq!(
        agent::free_ids_for_test(body),
        vec!["ling-3.0-flash-fin-free", "muse-spark-1.3-contributor-free"]
    );
    assert!(agent::free_ids_for_test("not json").is_empty());
    assert!(agent::free_ids_for_test(r#"{"wrong": []}"#).is_empty());
}

/// A catalog that flags nothing is a catalog of free models: Cloudflare's
/// hosted list has no `free` field, and reading "no flag" as "not free" would
/// leave the fallback empty on the one provider whose allowance is largest.
#[test]
fn a_list_that_flags_nothing_is_a_list_of_free_models() {
    let body = r#"{"data": [
        {"id": "@cf/meta/llama-3.3-70b-instruct-fp8-fast"},
        {"id": "@cf/qwen/qwen3.8-27b"}
    ]}"#;
    assert_eq!(
        agent::free_ids_for_test(body),
        vec![
            "@cf/meta/llama-3.3-70b-instruct-fp8-fast",
            "@cf/qwen/qwen3.8-27b"
        ]
    );
    // An entry that is flagged false is still not free, even in that list.
    let mixed = r#"{"data": [
        {"id": "@cf/meta/llama-3.3-70b-instruct-fp8-fast", "free": true},
        {"id": "@cf/moonshotai/kimi-k2.6", "free": false}
    ]}"#;
    assert_eq!(
        agent::free_ids_for_test(mixed),
        vec!["@cf/meta/llama-3.3-70b-instruct-fp8-fast"]
    );
}

/// A hosted catalog is asked what it has when a model is retired, because
/// every entry on it is answered within the same daily allowance - and an
/// ordinary provider with a key is not, because its other models cost money.
#[test]
fn which_endpoints_may_be_asked_for_their_other_models() {
    let cloudflare = agent::Endpoint::new(
        "https://api.cloudflare.com/client/v4/accounts/abc/ai/v1/chat/completions",
        "@cf/meta/llama-3.3-70b-instruct-fp8-fast",
        "token",
    );
    assert!(agent::catalog_is_free_for_test(&cloudflare));
    let groq = agent::Endpoint::new(
        "https://api.groq.com/openai/v1/chat/completions",
        "llama-3.3-70b-versatile",
        "gsk_test",
    );
    assert!(!agent::catalog_is_free_for_test(&groq));
}

/// The fallback must not grow a second copy of the model's own name: a
/// provider's id can contain the provider's prefix, and appending it again
/// asks for "llama-3.3-70b-instruct-fp8-fast-fp8-fast".
#[test]
fn the_fallback_does_not_repeat_the_model_inside_its_own_id() {
    assert_eq!(
        agent::without_repeats_for_test(vec![
            "@cf/meta/llama-3.3-70b-instruct-fp8-fast".to_owned(),
            "@cf/meta/llama-3.3-70b-instruct-fp8-fast-fp8-fast".to_owned(),
            "@cf/qwen/qwen3.8-27b".to_owned(),
        ]),
        vec![
            "@cf/meta/llama-3.3-70b-instruct-fp8-fast".to_owned(),
            "@cf/qwen/qwen3.8-27b".to_owned(),
        ]
    );
    // An ordinary id survives untouched.
    assert_eq!(
        agent::without_repeats_for_test(vec!["llama-3.3-70b-versatile".to_owned()]),
        vec!["llama-3.3-70b-versatile".to_owned()]
    );
    // The trap the first attempt fell into: comparing the whole id against
    // itself drops everything, because every id contains its own tail.
    assert_eq!(
        agent::without_repeats_for_test(vec!["@cf/qwen/qwen3.8-27b".to_owned()]),
        vec!["@cf/qwen/qwen3.8-27b".to_owned()]
    );
    // And the second: two real models whose names only start alike are both
    // kept, because neither one's name contains the part that separates them.
    assert_eq!(
        agent::without_repeats_for_test(vec!["llama-3.3".to_owned(), "llama-3.3-70b".to_owned()]),
        vec!["llama-3.3".to_owned(), "llama-3.3-70b".to_owned()]
    );
}

/// A big project is what made a 308 KB request: the read comes back long and is
/// re-sent every round behind it, so the read's own schema has to let a model
/// ask for less - and asking must actually narrow the answer, not be ignored.
#[test]
fn a_read_can_be_narrowed_to_the_first_clips() {
    let project = json!({
        "name": "holiday",
        "clips": [ { "id": "a" }, { "id": "b" }, { "id": "c" } ],
        "audio": { "tracks": [] }
    });
    let narrowed = agent::only_first_for_test(project.clone(), 2);
    assert_eq!(narrowed["clips"].as_array().map(Vec::len), Some(2));
    // Everything that is not the clip list survives: the document's shape is
    // not what was asked to be smaller.
    assert_eq!(narrowed["name"], "holiday");
    assert!(narrowed.get("audio").is_some());
    // Zero means all of it.
    assert_eq!(
        agent::only_first_for_test(project, 0)["clips"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
}

/// Once commands have been applied the editor is not offered again: the next
/// edit is a fresh list, and the one thing that must not happen is applying
/// what is already on the timeline a second time.
#[test]
fn the_editing_tool_is_offered_once_per_prompt() {
    let first = agent::next_tools_for_test(&[]);
    assert_eq!(first.as_array().map(Vec::len), Some(3));
    let after = agent::next_tools_for_test(&[json!({ "commands": [] })]);
    let names: Vec<&str> = after
        .as_array()
        .expect("a list of tools")
        .iter()
        .filter_map(|tool| tool["function"]["name"].as_str())
        .collect();
    assert!(!names.contains(&tools::EDIT_TOOL), "the editor is offered again: {names:?}");
    assert!(names.contains(&tools::READ_TOOL));
    assert!(names.contains(&tools::APPLIED_TOOL));
}

/// A retired model is retried with the next one; a wrong key or a malformed
/// request is not, because every model would refuse it the same way and the
/// retries would hide the reason.
#[test]
fn only_a_retired_model_is_worth_another_try() {
    assert!(agent::is_missing_model_for_test(
        "the model's server refused the request as malformed (400): \
         {\"error\":{\"type\":\"server_error\",\"message\":\"Upstream request failed: Model is unavailable.\"}}"
    ));
    assert!(agent::is_missing_model_for_test("Model not found"));
    assert!(agent::is_missing_model_for_test("model_not_found"));
    assert!(!agent::is_missing_model_for_test(
        "the free endpoint's shared limit is used up for now (429)"
    ));
    assert!(!agent::is_missing_model_for_test("the model's server refused this app (401)"));
}

/// A refusal must say what the service said. "400" alone sends the person back
/// with a number that names none of the dozen things that could be wrong.
#[test]
fn a_refusal_quotes_what_the_service_said() {
    let body = r#"{"error":{"type":"server_error","message":"Upstream request failed: Model is unavailable."}}"#;
    let said = agent::diagnose_for_test(400, body, 4096);
    assert!(said.contains("Model is unavailable"), "the service's own words are in it: {said}");
    assert!(said.contains("400"));
    assert!(said.contains("4096 bytes"), "how much was sent, so a size limit can be ruled out");

    // a 429 is an allowance, not a mistake: the answer is when it refills
    let limited = agent::diagnose_for_test(429, "{}", 10);
    assert!(limited.contains("free allowance"), "{limited}");
    assert!(
        limited.contains("refills on its own"),
        "it says what to do: {limited}"
    );

    // a 403 can be a model outside the free plan rather than a bad key, so the
    // advice covers both instead of sending the person to re-paste a good key
    let plan = agent::diagnose_for_test(
        403,
        r#"{"errors":[{"message":"model requires Workers Paid"}]}"#,
        10,
    );
    assert!(plan.contains("needs a paid plan"), "{plan}");
    assert!(plan.contains("account id"), "{plan}");
    assert!(plan.contains("another provider"), "{plan}");

    // a body that is not the documented shape is still quoted, not swallowed
    let odd = agent::diagnose_for_test(400, "<html>Bad Request</html>", 10);
    assert!(odd.contains("Bad Request"), "{odd}");
}
