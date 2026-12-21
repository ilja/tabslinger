//! Batch tool dispatch: working copy steps, reads, dry runs and commit.

use serde_json::{Map, Value, json};
use tabslinger_core::{
    Author, Command, FillWarning, OpenDocument, PlayabilityWarning, bars_view, validate,
};

use crate::args::{BatchArgs, ReadStep};
use crate::arguments::unknown_in_step;
use crate::call_tool::{Effect, ToolReply, check_guard, parse};
use crate::read_tools::bars_payload;
use crate::replies::{
    INVALID_ARGUMENTS_HINT, command_at, command_error_fields, command_hint, edit_success_map,
    error_map, error_reply, extend_object, insert_unfit, invalid_arguments, ok_map, reply,
    touched_json,
};
use crate::tool_table::{Run, tool};

/// Most playability warnings a batch reply lists.
const MAX_BATCH_PLAYABILITY: usize = 20;

pub(crate) fn batch_tool(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: BatchArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_guard(open, &args.guard) {
        return reply;
    }
    if args.steps.len() > 500 {
        return error_reply(
            open,
            "too_many_steps",
            &format!(
                "A batch takes at most 500 steps; this one has {}.",
                args.steps.len()
            ),
            Some("Split it into several batches."),
        );
    }
    run_batch(open, &args)
}

fn run_batch(open: &mut OpenDocument, args: &BatchArgs) -> ToolReply {
    let mut plan = open.document().plan();
    let mut reads = Vec::new();
    for (index, step) in args.steps.iter().enumerate() {
        let step_number = index + 1;
        let Some(tool_name) = step.get("tool").and_then(Value::as_str) else {
            return batch_failure(
                open,
                "invalid_arguments",
                "Each batch step needs a string \"tool\" field.",
                Some(INVALID_ARGUMENTS_HINT),
                step_number,
                None,
            );
        };
        let is_read = tool_name == "get_bars" || tool_name == "validate";
        let batchable =
            tool(tool_name).filter(|definition| is_read || matches!(definition.run, Run::Edit(_)));
        let unknown = batchable
            .zip(step.as_object())
            .and_then(|(definition, step)| unknown_in_step(definition, step));
        if let Some(message) = unknown {
            return batch_failure(
                open,
                "invalid_arguments",
                &message,
                Some(INVALID_ARGUMENTS_HINT),
                step_number,
                Some(tool_name),
            );
        }
        if is_read {
            let read_step: ReadStep = match serde_json::from_value(step.clone()) {
                Ok(read_step) => read_step,
                Err(error) => {
                    return batch_failure(
                        open,
                        "invalid_arguments",
                        &error.to_string(),
                        Some(INVALID_ARGUMENTS_HINT),
                        step_number,
                        Some(tool_name),
                    );
                }
            };
            let payload = match read_step {
                ReadStep::GetBars(query) => {
                    match bars_view(plan.song(), query.track, query.first_bar, query.last_bar) {
                        Ok(view) => bars_payload(&query, &view),
                        Err(error) => {
                            return batch_failure(
                                open,
                                error.code(),
                                &error.to_string(),
                                command_hint(error.code()),
                                step_number,
                                Some(tool_name),
                            );
                        }
                    }
                }
                ReadStep::Validate(query) => {
                    match validate(plan.song(), query.first_bar, query.last_bar) {
                        Ok(view) => serde_json::to_value(view).expect("validate view serializes"),
                        Err(error) => {
                            return batch_failure(
                                open,
                                error.code(),
                                &error.to_string(),
                                command_hint(error.code()),
                                step_number,
                                Some(tool_name),
                            );
                        }
                    }
                }
            };
            let mut entry = Map::new();
            entry.insert("step".into(), json!(step_number));
            entry.insert("tool".into(), json!(tool_name));
            extend_object(&mut entry, payload);
            reads.push(Value::Object(entry));
            continue;
        }
        if tool(tool_name).is_some_and(|definition| matches!(definition.run, Run::Edit(_))) {
            let command: Command = match serde_json::from_value(step.clone()) {
                Ok(command) => command,
                Err(error) => {
                    return batch_failure(
                        open,
                        "invalid_arguments",
                        &error.to_string(),
                        Some(INVALID_ARGUMENTS_HINT),
                        step_number,
                        Some(tool_name),
                    );
                }
            };
            match plan.run(&command) {
                Ok(next) => plan = next,
                Err(error) => {
                    let mut map = error_map(
                        open,
                        error.code(),
                        &error.to_string(),
                        command_hint(error.code()),
                    );
                    map.insert("rolled_back".into(), json!(true));
                    map.insert("failed_step".into(), json!(step_number));
                    map.insert("tool".into(), json!(tool_name));
                    command_error_fields(&mut map, &error, command_at(&command));
                    return reply(true, map, Effect::None);
                }
            }
            continue;
        }
        if tool(tool_name).is_some() {
            return batch_failure(
                open,
                "not_batchable",
                &format!("{tool_name} cannot run inside a batch."),
                None,
                step_number,
                Some(tool_name),
            );
        }
        return batch_failure(
            open,
            "unknown_tool",
            &format!("There is no tool {tool_name}."),
            None,
            step_number,
            Some(tool_name),
        );
    }

    let preview = open.document().preview(&plan);
    if args.require_complete && !preview.warnings.is_empty() {
        let mut map = error_map(
            open,
            "incomplete_bars",
            &format!(
                "require_complete: {} touched bars are short or long. Nothing was applied.",
                preview.warnings.len()
            ),
            None,
        );
        map.insert("rolled_back".into(), json!(true));
        map.insert(
            "warnings".into(),
            serde_json::to_value(&preview.warnings).expect("warnings serialize"),
        );
        return reply(true, map, Effect::None);
    }
    let playability = open.document().playability_of(&plan);
    if args.dry_run {
        let mut map = ok_map(open);
        map.insert("label".into(), json!(args.label));
        map.insert("changed".into(), json!(preview.changed));
        map.insert(
            "touched".into(),
            touched_json(&preview.touched, plan.song()),
        );
        map.insert(
            "created".into(),
            serde_json::to_value(&preview.created).expect("created positions serialize"),
        );
        map.insert(
            "replaced".into(),
            serde_json::to_value(&preview.replaced).expect("replaced entries serialize"),
        );
        map.insert(
            "warnings".into(),
            warnings_json(&preview.warnings, &playability),
        );
        insert_unfit(&mut map, &preview.unfit);
        insert_tracks(&mut map, &preview.tracks);
        map.insert("dry_run".into(), json!(true));
        map.insert("reads".into(), Value::Array(reads));
        return reply(false, map, Effect::None);
    }
    let outcome = open
        .session_mut()
        .edit_document(|document| document.commit_plan(Author::Agent, &args.label, plan));
    let effect = if outcome.changed {
        Effect::Edited(outcome.touched.clone())
    } else {
        Effect::None
    };
    let mut map = edit_success_map(open, &args.label, &outcome);
    map.insert(
        "warnings".into(),
        warnings_json(&outcome.warnings, &playability),
    );
    insert_tracks(&mut map, &outcome.tracks);
    map.insert("dry_run".into(), json!(false));
    map.insert("reads".into(), Value::Array(reads));
    reply(false, map, effect)
}

/// Fill warnings, then the first playability warnings.
fn warnings_json(fill: &[FillWarning], playability: &[PlayabilityWarning]) -> Value {
    let fill = fill.iter().map(|warning| json!(warning));
    let playability = playability
        .iter()
        .take(MAX_BATCH_PLAYABILITY)
        .map(|warning| json!(warning));
    Value::Array(fill.chain(playability).collect())
}

/// The numbers added and moved tracks got, in step order; left out when there are none.
fn insert_tracks(map: &mut Map<String, Value>, tracks: &[u32]) {
    if !tracks.is_empty() {
        map.insert("tracks".into(), json!(tracks));
    }
}

fn batch_failure(
    open: &OpenDocument,
    code: &str,
    message: &str,
    hint: Option<&str>,
    failed_step: usize,
    tool_name: Option<&str>,
) -> ToolReply {
    let mut map = error_map(open, code, message, hint);
    map.insert("rolled_back".into(), json!(true));
    map.insert("failed_step".into(), json!(failed_step));
    if let Some(tool_name) = tool_name {
        map.insert("tool".into(), json!(tool_name));
    }
    reply(true, map, Effect::None)
}
