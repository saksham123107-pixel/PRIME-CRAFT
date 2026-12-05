// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The editing tools, as an AI sees them: the engine's own [`Command`] type
//! and its own effect catalogue, described rather than duplicated.
//!
//! Nothing here knows what a cut or a keyframe is. A command is understood by
//! [`Command`], whose doc comments are the descriptions a model is given, and
//! an effect is whatever [`Catalogue`] has loaded. A package the app gains
//! tomorrow is a tool knob tomorrow, with no code in this file changing.

use concat_effects::catalogue::{Catalogue, Package};
use concat_project::Command;
use schemars::generate::SchemaSettings;
use schemars::SchemaGenerator;
use serde_json::{json, Value};

/// The editing tool's name. One tool, not fifty-seven: the commands are
/// applied as one undoable step, which is exactly what a prompt that moves
/// several clips at once should be.
pub const EDIT_TOOL: &str = "edit_timeline";

/// The reading tool's name.
/// Reading the project. Named `read` because that is the name the free
/// endpoint's gate looks for in a client's tool list - any other name is
/// refused there, so the tool a person's project is read with keeps it.
pub const READ_TOOL: &str = "read";

/// The tool that says what is already applied.
pub const APPLIED_TOOL: &str = "applied_commands";

/// The commands a model may send, as a JSON Schema.
///
/// Generated from [`Command`] itself, so the descriptions are the engine's
/// own doc comments and cannot drift from what `apply` accepts. Inline
/// subschemas: a model reading a `$ref` table spends its budget on indirection
/// rather than on the commands.
pub fn command_schema() -> Value {
    let settings = SchemaSettings::default().with(|settings| settings.inline_subschemas = true);
    let generator = SchemaGenerator::new(settings);
    generator
        .into_root_schema_for::<Vec<Command>>()
        .to_value()
}

/// What a model is told about the editing tool, in the form MCP asks for.
pub fn edit_tool() -> Value {
    json!({
        "name": EDIT_TOOL,
        "description": "Edit the open project. Send every command for the requested change \
                        in one call, in the order they must happen; they apply as a single \
                        undo step. Call read first to learn the ids.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "commands": command_schema(),
            },
            "required": ["commands"],
        },
    })
}

/// A command list that has already been applied, as the request carries it.
///
/// Not the editing tool: it cannot be used to ask for another edit, and
/// offering it again would let a model repeat what is already on the timeline.
/// It exists so the request can say *which* commands are already applied
/// without re-sending them - the largest thing a long prompt accumulates - and
/// so the next round continues from them instead of from nothing.
pub fn applied_commands_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "note": {
                "type": "string",
                "description": "One short sentence: what these already-applied commands did.",
            },
        },
    })
}

/// Every effect, filter, transition and generator a clip can carry, with the
/// knobs each one takes - generated from the catalogue, so it is the truth
/// about what this build can do rather than a list someone maintained.
pub fn effect_catalogue() -> Value {
    let packages: Vec<Value> = Catalogue::builtin().packages().map(describe).collect();
    json!(packages)
}

/// One package, as a model needs it: what it is called, what to send for it,
/// and which knobs it takes with their ranges.
fn describe(package: &Package) -> Value {
    let meta = &package.manifest.effect;
    let params: Vec<Value> = package
        .manifest
        .params
        .iter()
        .map(|param| {
            let mut knob = json!({
                "key": param.key,
                "label": param.label,
                "min": param.min,
                "max": param.max,
                "default": param.default,
            });
            if !param.unit.is_empty() {
                knob["unit"] = json!(param.unit);
            }
            // Keyframes are only carried by a command that knows the
            // property, so saying which knobs animate is what tells a model
            // when asking for one is possible at all.
            if param.animate {
                knob["animated"] = json!(true);
            }
            if !param.values.is_empty() {
                knob["values"] = json!(param.values);
                knob["labels"] = json!(param.labels);
            }
            knob
        })
        .collect();
    json!({
        "id": meta.id,
        "name": meta.name,
        // A catalogue card's own word for it: "effect", "filter", "transition",
        // "generator", "audio". Debug rather than Serialize, since the engine
        // keeps the enum for reading manifests and this is the only place the
        // name is wanted.
        "kind": format!("{:?}", meta.kind).to_lowercase(),
        "category": meta.category,
        "params": params,
    })
}
