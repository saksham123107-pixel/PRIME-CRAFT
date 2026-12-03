// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What the tools promise a model: the commands it is offered are the ones
//! the engine accepts, and every effect the app can draw is among them.

use super::*;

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
