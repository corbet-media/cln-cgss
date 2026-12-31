//! Typed brief and story output schema (`story.arc`) with all-faults-at-once validation.

use std::collections::BTreeSet;

use cgs::noun::is_plain_name;
use cgs::{Refusal, Result};
use schemars::{JsonSchema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const KIND_STORY: &str = "story.arc";

/// Explicit rights carried by every story order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BriefRights {
    pub holder: String,
    pub license: String,
    pub territories: Vec<String>,
    pub audience: String,
}

/// One ordered narrative beat inside a `story.arc` work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoryBeat {
    /// Plain lowercase slug (e.g. "crack", "collapse", "beat-1"); never "beat".
    pub id: String,
    pub title: String,
    pub turn: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub who: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obstacle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// Concrete observable action, object, or scene detail (show, don't tell).
    pub picture: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer_knows: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plotline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focalizer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teller: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motifs_used: Vec<String>,
    /// Narrative telling of this beat.
    pub prose: String,
}

/// Structured story payload written by a model or handed in directly via `brief.written`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WrittenStory {
    pub title: String,
    pub premise: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stakes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grounding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motifs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chronology: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focalization: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focalizer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teller: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending: Option<String>,
    pub beats: Vec<StoryBeat>,
}

/// Canonical `story.json` document emitted as the `story` output role.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoryDocument {
    pub title: String,
    pub premise: String,
    pub characters: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stakes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    pub grounding: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motifs: Vec<String>,
    pub arc: String,
    pub opening: String,
    pub chronology: String,
    pub focalization: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focalizer: Option<String>,
    pub narrator: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teller: Option<String>,
    pub ending: String,
    pub beats: Vec<StoryBeat>,
}

/// Order brief for `story.arc`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoryBrief {
    pub title: String,
    pub premise: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 32))]
    pub target_beats: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<WrittenStory>,
    pub rights: BriefRights,
}

impl StoryBrief {
    pub fn from_map(map: &Map<String, Value>) -> Result<Self> {
        let faults = collect_brief_faults(map);
        if !faults.is_empty() {
            return Err(Refusal::invalid(faults.join("; ")));
        }
        let parsed: StoryBrief = serde_json::from_value(Value::Object(map.clone()))
            .map_err(|e| Refusal::invalid(format!("brief: {e}")))?;
        Ok(parsed)
    }
}

pub fn validate(kind: &str, map: &Map<String, Value>) -> Result<()> {
    match kind {
        KIND_STORY => StoryBrief::from_map(map).map(|_| ()),
        other => Err(Refusal::invalid(format!("cgss makes no kind {other:?}"))),
    }
}

fn check_unknown(obj: &Map<String, Value>, prefix: &str, allowed: &[&str], out: &mut Vec<String>) {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            out.push(format!(
                "{path}: unknown field (allowed here: {})",
                allowed.join(", ")
            ));
        }
    }
}

fn check_non_blank_str(obj: &Map<String, Value>, key: &str, prefix: &str, out: &mut Vec<String>) {
    let path = if prefix.is_empty() {
        key.to_owned()
    } else {
        format!("{prefix}.{key}")
    };
    match obj.get(key) {
        None => out.push(format!("{path}: required non-empty string")),
        Some(Value::String(s)) if s.trim().is_empty() => {
            out.push(format!("{path}: must not be blank"));
        }
        Some(Value::String(_)) => {}
        Some(_) => out.push(format!("{path}: expected a string")),
    }
}

fn check_opt_non_blank_str(
    obj: &Map<String, Value>,
    key: &str,
    prefix: &str,
    out: &mut Vec<String>,
) {
    let Some(val) = obj.get(key).filter(|v| !v.is_null()) else {
        return;
    };
    let path = if prefix.is_empty() {
        key.to_owned()
    } else {
        format!("{prefix}.{key}")
    };
    match val {
        Value::String(s) if !s.trim().is_empty() => {}
        Value::String(_) => out.push(format!("{path}: must not be blank")),
        _ => out.push(format!("{path}: expected a non-empty string")),
    }
}

fn check_string_list(obj: &Map<String, Value>, key: &str, prefix: &str, out: &mut Vec<String>) {
    let Some(val) = obj.get(key).filter(|v| !v.is_null()) else {
        return;
    };
    let path = if prefix.is_empty() {
        key.to_owned()
    } else {
        format!("{prefix}.{key}")
    };
    let Some(arr) = val.as_array() else {
        out.push(format!("{path}: expected an array of strings"));
        return;
    };
    for (idx, item) in arr.iter().enumerate() {
        match item {
            Value::String(s) if !s.trim().is_empty() => {}
            Value::String(_) => out.push(format!("{path}[{idx}]: must not be blank")),
            _ => out.push(format!("{path}[{idx}]: expected a string")),
        }
    }
}

fn collect_brief_faults(map: &Map<String, Value>) -> Vec<String> {
    const TOP: &[&str] = &[
        "title",
        "premise",
        "audience",
        "targetBeats",
        "facts",
        "constraints",
        "alt",
        "seed",
        "written",
        "rights",
    ];
    const RIGHTS: &[&str] = &["holder", "license", "territories", "audience"];
    const WRITTEN: &[&str] = &[
        "title",
        "premise",
        "characters",
        "conflict",
        "stakes",
        "change",
        "grounding",
        "setting",
        "theme",
        "motifs",
        "arc",
        "opening",
        "chronology",
        "focalization",
        "focalizer",
        "narrator",
        "teller",
        "ending",
        "beats",
    ];
    const BEAT: &[&str] = &[
        "id",
        "title",
        "turn",
        "who",
        "goal",
        "obstacle",
        "outcome",
        "picture",
        "feel",
        "viewerKnows",
        "plotline",
        "place",
        "time",
        "focalizer",
        "teller",
        "motifsUsed",
        "prose",
    ];

    let mut faults = Vec::new();
    check_unknown(map, "", TOP, &mut faults);
    check_non_blank_str(map, "title", "", &mut faults);
    check_non_blank_str(map, "premise", "", &mut faults);

    if let Some(v) = map.get("targetBeats").filter(|v| !v.is_null()) {
        match v.as_u64() {
            Some(n) if (1..=32).contains(&n) => {}
            _ => faults.push("targetBeats: integer in 1..=32".to_owned()),
        }
    }
    if let Some(v) = map.get("seed").filter(|v| !v.is_null())
        && v.as_u64().is_none()
    {
        faults.push("seed: expected a non-negative integer".to_owned());
    }
    check_opt_non_blank_str(map, "alt", "", &mut faults);
    check_opt_non_blank_str(map, "audience", "", &mut faults);
    check_string_list(map, "facts", "", &mut faults);
    check_string_list(map, "constraints", "", &mut faults);

    match map.get("rights") {
        None => faults
            .push("rights: required object { holder, license, territories, audience }".to_owned()),
        Some(Value::Object(r)) => {
            check_unknown(r, "rights", RIGHTS, &mut faults);
            check_non_blank_str(r, "holder", "rights", &mut faults);
            check_non_blank_str(r, "license", "rights", &mut faults);
            check_non_blank_str(r, "audience", "rights", &mut faults);
            match r.get("territories") {
                None => faults.push("rights.territories: required non-empty array".to_owned()),
                Some(Value::Array(arr)) if arr.is_empty() => {
                    faults
                        .push("rights.territories: at least one code (e.g. [\"001\"])".to_owned());
                }
                Some(Value::Array(arr)) => {
                    if arr
                        .iter()
                        .any(|t| t.as_str().is_none_or(|s| s.trim().is_empty()))
                    {
                        faults.push(
                            "rights.territories: entries must be non-blank strings".to_owned(),
                        );
                    }
                }
                Some(_) => faults.push("rights.territories: expected array of strings".to_owned()),
            }
        }
        Some(_) => faults.push("rights: expected an object".to_owned()),
    }

    if let Some(w_val) = map.get("written").filter(|v| !v.is_null()) {
        match w_val.as_object() {
            None => faults.push("written: expected an object".to_owned()),
            Some(w) => {
                check_unknown(w, "written", WRITTEN, &mut faults);
                check_non_blank_str(w, "title", "written", &mut faults);
                check_non_blank_str(w, "premise", "written", &mut faults);
                check_string_list(w, "characters", "written", &mut faults);
                check_string_list(w, "motifs", "written", &mut faults);
                for opt in [
                    "conflict",
                    "stakes",
                    "change",
                    "grounding",
                    "setting",
                    "theme",
                    "arc",
                    "opening",
                    "chronology",
                    "focalization",
                    "focalizer",
                    "narrator",
                    "teller",
                    "ending",
                ] {
                    check_opt_non_blank_str(w, opt, "written", &mut faults);
                }
                match w.get("beats") {
                    None => faults.push("written.beats: required non-empty array".to_owned()),
                    Some(Value::Array(beats)) if beats.is_empty() => {
                        faults.push("written.beats: at least one beat is required".to_owned());
                    }
                    Some(Value::Array(beats)) => {
                        let mut seen_ids = BTreeSet::new();
                        for (idx, b_val) in beats.iter().enumerate() {
                            let prefix = format!("written.beats[{idx}]");
                            match b_val.as_object() {
                                None => faults.push(format!("{prefix}: expected an object")),
                                Some(b) => {
                                    check_unknown(b, &prefix, BEAT, &mut faults);
                                    check_non_blank_str(b, "id", &prefix, &mut faults);
                                    if let Some(Value::String(id)) = b.get("id")
                                        && !id.trim().is_empty()
                                    {
                                        if !is_plain_name(id) {
                                            faults.push(format!(
                                                "{prefix}.id {id:?}: use lowercase letters, digits, and hyphens"
                                            ));
                                        } else if id == "beat" {
                                            faults.push(format!(
                                                "{prefix}.id \"beat\": reserved for the summary beat mark; choose another beat id"
                                            ));
                                        } else if !seen_ids.insert(id.as_str()) {
                                            faults.push(format!(
                                                "{prefix}.id {id:?}: duplicate beat id"
                                            ));
                                        }
                                    }
                                    check_non_blank_str(b, "title", &prefix, &mut faults);
                                    check_non_blank_str(b, "turn", &prefix, &mut faults);
                                    check_non_blank_str(b, "picture", &prefix, &mut faults);
                                    check_non_blank_str(b, "prose", &prefix, &mut faults);
                                    check_string_list(b, "who", &prefix, &mut faults);
                                    check_string_list(b, "motifsUsed", &prefix, &mut faults);
                                    for opt in [
                                        "goal",
                                        "obstacle",
                                        "outcome",
                                        "feel",
                                        "viewerKnows",
                                        "plotline",
                                        "place",
                                        "time",
                                        "focalizer",
                                        "teller",
                                    ] {
                                        check_opt_non_blank_str(b, opt, &prefix, &mut faults);
                                    }
                                }
                            }
                        }
                    }
                    Some(_) => faults.push("written.beats: expected an array".to_owned()),
                }
            }
        }
    }

    faults
}

pub fn schema_for(kind: &str) -> Result<Value> {
    if kind != KIND_STORY {
        return Err(Refusal::invalid(format!("cgss makes no kind {kind:?}")));
    }
    let mut generator = SchemaGenerator::default();
    let mut schema = generator.root_schema_for::<StoryBrief>().to_value();
    if let Some(obj) = schema.as_object_mut() {
        obj.insert(
            "examples".to_owned(),
            json!([
                {
                    "title": "The cracked hearth stone",
                    "premise": "A proud baker patches a cracked oven stone until market eve forces an honest rebuild in front of her apprentice.",
                    "targetBeats": 3,
                    "rights": {
                        "holder": "House",
                        "license": "CC-BY-4.0",
                        "territories": ["001"],
                        "audience": "general"
                    }
                },
                {
                    "title": "The cracked hearth stone",
                    "premise": "A proud baker patches a cracked oven stone until market eve forces an honest rebuild.",
                    "written": {
                        "title": "The cracked hearth stone",
                        "premise": "A proud baker patches a cracked oven stone until market eve forces an honest rebuild.",
                        "beats": [
                            {
                                "id": "crack",
                                "title": "Scorched undersides",
                                "turn": "inciting",
                                "who": ["Mara", "Tomas"],
                                "picture": "Charred loaf bottoms scraped onto a tray behind half-shut shutters.",
                                "prose": "Mara scrapes the burnt crusts off the first tray before Tomas turns from the flour bin."
                            },
                            {
                                "id": "collapse",
                                "title": "Open shutters",
                                "turn": "climax",
                                "who": ["Mara", "Tomas"],
                                "picture": "The hearth stone splits; Mara unbolts the street shutters and calls Tomas in.",
                                "prose": "When the stone cracks across the middle, Mara opens the shutters to the street and hands Tomas the chisel."
                            }
                        ]
                    },
                    "rights": {
                        "holder": "House",
                        "license": "CC-BY-4.0",
                        "territories": ["001"],
                        "audience": "general"
                    }
                }
            ]),
        );
    }
    Ok(schema)
}

pub fn schema_files() -> Vec<(&'static str, String)> {
    let val = schema_for(KIND_STORY).expect("valid story schema");
    let mut text = serde_json::to_string_pretty(&val).expect("serialize schema");
    text.push('\n');
    vec![("story.arc.brief.json", text)]
}
