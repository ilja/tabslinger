//! MCP tool argument types and their JSON schemas.

use schemars::JsonSchema;
use serde::Deserialize;
use tabslinger_core::{Command, Revision};

fn one() -> u32 {
    1
}

fn twenty() -> u32 {
    20
}

fn batch_label() -> String {
    "batch".into()
}

/// Required on every Write tool.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Guard {
    /// Id of the open document, from get_outline ("d1").
    pub document: String,
    /// The revision your last read or write returned. A stale value changes nothing.
    pub expected_revision: Revision,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct EditArgs<C> {
    #[serde(flatten)]
    pub guard: Guard,
    #[serde(flatten)]
    pub command: C,
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
pub struct ReadArgs {
    /// Optional; when given it must be the open document.
    #[serde(default)]
    pub document: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum BarsFormat {
    #[default]
    Text,
    Json,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct BarsQuery {
    #[serde(default = "one")]
    pub track: u32,
    #[serde(default = "one")]
    pub first_bar: u32,
    /// Default: the last bar.
    #[serde(default)]
    pub last_bar: Option<u32>,
    #[serde(default)]
    pub format: BarsFormat,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct GetBarsArgs {
    #[serde(default)]
    pub document: Option<String>,
    #[serde(flatten)]
    pub query: BarsQuery,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct GetHistoryArgs {
    #[serde(default)]
    pub document: Option<String>,
    /// Newest steps to list, 1 to 500. Default 20.
    #[serde(default = "twenty")]
    pub limit: u32,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct HistoryArgs {
    #[serde(flatten)]
    pub guard: Guard,
    /// The edit's revision. Default: undo the newest agent edit not undone / redo the newest undone one.
    #[serde(default)]
    pub revision: Option<Revision>,
}

/// Batch steps (schema only; call_tool parses steps one by one).
#[expect(dead_code, reason = "schema only; call_tool parses steps one by one")]
#[derive(JsonSchema)]
#[serde(untagged)]
pub enum BatchStep {
    Edit(Command),
    Read(ReadStep),
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum ReadStep {
    GetBars(BarsQuery),
    Validate(ValidateQuery),
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
pub struct ValidateQuery {
    /// Default: the first bar.
    #[serde(default)]
    pub first_bar: Option<u32>,
    /// Default: the last bar.
    #[serde(default)]
    pub last_bar: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct ValidateArgs {
    #[serde(default)]
    pub document: Option<String>,
    #[serde(flatten)]
    pub query: ValidateQuery,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct BatchArgs {
    #[serde(flatten)]
    pub guard: Guard,
    /// Undo label. Default "batch".
    #[serde(default = "batch_label")]
    pub label: String,
    /// Up to 500 steps; each is {"tool": ..., ...that tool's arguments without document}.
    #[schemars(with = "Vec<BatchStep>")]
    pub steps: Vec<serde_json::Value>,
    /// Check everything, commit nothing.
    #[serde(default)]
    pub dry_run: bool,
    /// Roll back when any touched bar is short or long.
    #[serde(default)]
    pub require_complete: bool,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct OpenArgs {
    #[serde(flatten)]
    pub guard: Guard,
    /// Absolute path ending in .tabslinger.
    pub path: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct SaveAsArgs {
    #[serde(flatten)]
    pub guard: Guard,
    pub path: String,
    /// Replace an existing TabSlinger document at path.
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
pub struct PlayArgs {
    #[serde(default)]
    pub document: Option<String>,
    /// First bar to play. Default: the first.
    #[serde(default)]
    pub from_bar: Option<u32>,
    /// Last bar to play. Default: the end of the song.
    #[serde(default)]
    pub to_bar: Option<u32>,
    /// Turn the transport's loop on or off; loops the bars played. Default: leave it.
    #[serde(default, rename = "loop")]
    pub looping: Option<bool>,
    /// Percent of the written tempo, 25 to 200, same pitch. Default: leave it.
    #[serde(default)]
    pub speed: Option<u16>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct ExportArgs {
    #[serde(flatten)]
    pub guard: Guard,
    /// Absolute path ending in .wav.
    pub path: String,
    /// Replace an existing WAV file at path.
    #[serde(default)]
    pub overwrite: bool,
    /// Track numbers to hear, muted or not. Default: the mix as the song plays it.
    #[serde(default)]
    pub tracks: Option<Vec<u32>>,
    /// Default: the first bar.
    #[serde(default)]
    pub from_bar: Option<u32>,
    /// Default: the last bar.
    #[serde(default)]
    pub to_bar: Option<u32>,
}
