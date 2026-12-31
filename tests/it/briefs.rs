use std::path::Path;

use cgs::Code;
use cgs::descriptions::Uses;
use cgs::kit::Generator;
use cgss::brief::{self, KIND_STORY};
use cgss::generator::{MISTAKES_MD, Story, USES_TOML};
use serde_json::json;

#[test]
fn committed_schema_matches_generated_schema_and_validates_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("schema");
    for (file, expected) in brief::schema_files() {
        let on_disk = std::fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("missing schema {file}: {e}"));
        assert_eq!(
            on_disk, expected,
            "stale schema {file}; run cgss schema --write"
        );
        let schema_val: serde_json::Value = serde_json::from_str(&on_disk).unwrap();
        let examples = schema_val
            .get("examples")
            .and_then(|v| v.as_array())
            .expect("schema examples");
        assert!(!examples.is_empty());
        let validator = jsonschema::validator_for(&schema_val).unwrap();
        for ex in examples {
            assert!(
                validator.is_valid(ex),
                "schema {file} rejected its example: {ex}"
            );
            brief::validate(KIND_STORY, ex.as_object().unwrap()).unwrap();
        }
    }
}

#[test]
fn declaration_uses_and_mistakes_are_valid() {
    Story.declaration().check().unwrap();
    let uses = Uses::from_toml(USES_TOML).unwrap();
    assert!(uses.category.contains_key("brand"));
    assert!(uses.category.contains_key("story"));
    assert!(uses.category.contains_key("outline"));
    assert!(uses.category.contains_key("tone"));
    assert_eq!(uses.category["brand"].len(), 6);
    assert_eq!(uses.category["story"].len(), 34);
    assert_eq!(uses.category["outline"].len(), 7);
    assert_eq!(uses.category["tone"].len(), 31);
    assert!(!uses.category["tone"].contains_key("line-syllables"));
    assert!(!uses.category["tone"].contains_key("rhyme"));

    let entries: Vec<&str> = MISTAKES_MD.split("\n## ").skip(1).collect();
    assert!(entries.len() >= 10, "expected story mistakes catalogue");
    for entry in entries {
        assert!(entry.contains("**what goes wrong**"), "{entry}");
        assert!(entry.contains("**how to spot it**"), "{entry}");
        assert!(entry.contains("**what to do**"), "{entry}");
    }
}

#[test]
fn invalid_briefs_report_all_faults_at_once() {
    let err = brief::validate(
        KIND_STORY,
        json!({
            "title": "   ",
            "premise": "",
            "targetBeats": 0,
            "seed": "not-a-number",
            "facts": ["  "],
            "constraints": [""],
            "unknownExtra": true,
            "written": {
                "title": " ",
                "premise": "ok",
                "conflict": "   ",
                "beats": [
                    {
                        "id": "beat",
                        "title": " ",
                        "turn": "",
                        "goal": "   ",
                        "picture": " ",
                        "prose": ""
                    }
                ]
            },
            "rights": {
                "holder": " ",
                "license": "",
                "territories": [],
                "audience": ""
            }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap_err();
    assert_eq!(err.code, Code::Invalid);
    for needle in [
        "unknownExtra",
        "title",
        "premise",
        "targetBeats",
        "seed",
        "facts[0]",
        "constraints[0]",
        "rights.holder",
        "rights.license",
        "rights.territories",
        "rights.audience",
        "written.title",
        "written.conflict",
        "written.beats[0].id",
        "written.beats[0].title",
        "written.beats[0].turn",
        "written.beats[0].goal",
        "written.beats[0].picture",
        "written.beats[0].prose",
    ] {
        assert!(
            err.reason.contains(needle),
            "missing {needle}: {}",
            err.reason
        );
    }

    let slug_err = brief::validate(
        KIND_STORY,
        json!({
            "title": "T",
            "premise": "P",
            "facts": ["   "],
            "written": {
                "title": "T",
                "premise": "P",
                "beats": [
                    { "id": "beat", "title": "A", "turn": "setup", "picture": "pic", "prose": "text" },
                    { "id": "Bad_Slug", "title": "B", "turn": "climax", "picture": "pic", "prose": "text" },
                    { "id": "dup", "title": "C", "turn": "return", "picture": "pic", "prose": "text" },
                    { "id": "dup", "title": "D", "turn": "resolution", "picture": "pic", "prose": "text" }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap_err();
    assert!(slug_err.reason.contains("facts[0]"), "{}", slug_err.reason);
    assert!(slug_err.reason.contains("\"beat\""), "{}", slug_err.reason);
    assert!(slug_err.reason.contains("Bad_Slug"), "{}", slug_err.reason);
    assert!(
        slug_err.reason.contains("duplicate beat id"),
        "{}",
        slug_err.reason
    );
}
