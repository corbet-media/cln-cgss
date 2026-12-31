use std::path::PathBuf;
use std::process::Command;

use cgs::door::FileDoor;
use cgs::kit;
use cgs::models::{FileCai, Wait};
use cgs::noun::{Digest, OrderId, Zone};
use cgs::store::OrderState;
use cgss::brief::{self, KIND_STORY};
use cgss::generator::Story;
use serde_json::{Map, Value, json};

use crate::common::{World, make_order, write_bundle_file};

fn cgss_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_cgss"))
}

#[test]
fn skill_examples_validate_and_run_cleanly() {
    let skill_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("skill/README.md");
    let skill = std::fs::read_to_string(&skill_path).unwrap();
    assert!(
        skill.lines().count() <= 140,
        "skill/README.md should be <= 2 pages (got {} lines)",
        skill.lines().count()
    );

    let mut json_blocks: Vec<Value> = Vec::new();
    let mut lines = skill.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "```json" {
            let mut body = String::new();
            for inner in lines.by_ref() {
                if inner.trim() == "```" {
                    break;
                }
                body.push_str(inner);
                body.push('\n');
            }
            let val: Value = serde_json::from_str(&body).unwrap();
            json_blocks.push(val);
        }
    }
    assert_eq!(
        json_blocks.len(),
        2,
        "expected cai and written brief examples in skill/README.md"
    );

    let world = World::new("skill-examples");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);
    let schema = brief::schema_for(KIND_STORY).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();

    // Example 1: cai text-generation with prepared answer file.
    let cai_brief = &json_blocks[0];
    assert!(validator.is_valid(cai_brief));
    let ex_dir = world.dir.join("cai");
    let cai = FileCai::new(&ex_dir, Wait::NowAnyTier);
    let ord1 = make_order(KIND_STORY, cai_brief.clone());
    let mut env1 = world.env(&ord1, &door);
    env1.models = Some(&cai);
    assert!(kit::run(&Story, &ord1, &env1).is_err());
    let key = format!("{}.1", ord1.order);
    let out_dir = ex_dir.join(&key).join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let model_story = serde_json::to_vec(&json_blocks[1]["written"]).unwrap();
    std::fs::write(out_dir.join("story.json"), &model_story).unwrap();
    let res = json!({
        "version": 1,
        "order_id": ord1.order.to_string(),
        "slice_id": ord1.order.to_string(),
        "request_id": key,
        "job_id": "job-skill",
        "execution": "completed",
        "failure_class": "none",
        "maker": "house-ai",
        "model": "story-model",
        "session_id": "s-skill",
        "usage": {},
        "outputs": [{
            "path": "story.json",
            "sha256": Digest::of(&model_story).hex(),
            "media_type": "application/json",
            "size": model_story.len()
        }]
    });
    std::fs::write(out_dir.join("result.json"), res.to_string()).unwrap();
    let out1 = kit::run(&Story, &ord1, &env1).unwrap();
    assert_eq!(out1.state, OrderState::Made);

    // Example 2: caller-written directly.
    let written_brief = &json_blocks[1];
    assert!(validator.is_valid(written_brief));
    let ord2 = make_order(KIND_STORY, written_brief.clone());
    let mut env2 = world.env(&ord2, &door);
    env2.models = Some(&cai);
    let out2 = kit::run(&Story, &ord2, &env2).unwrap();
    assert_eq!(out2.state, OrderState::Made);
}

#[test]
fn cli_runs_schema_declaration_store_commands_and_rough_vs_finished_links() {
    let bin = cgss_bin();
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let help_out = Command::new(&bin).arg("--help").output().unwrap();
    assert!(help_out.status.success());
    let help_txt = String::from_utf8_lossy(&help_out.stderr);
    assert!(help_txt.contains("declaration"), "{help_txt}");
    assert!(help_txt.contains("conform"), "{help_txt}");

    let schema_check = Command::new(&bin)
        .current_dir(&manifest_dir)
        .args(["schema", "--check"])
        .output()
        .unwrap();
    assert!(schema_check.status.success());

    let decl_out = Command::new(&bin).arg("declaration").output().unwrap();
    assert!(decl_out.status.success());
    let decl: cgs::noun::Declaration = serde_json::from_slice(&decl_out.stdout).unwrap();
    assert_eq!(decl.letter, "s");
    assert_eq!(decl.kinds[0].kind, KIND_STORY);

    let world = World::new("cli-e2e");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let cai_dir = world.dir.join("empty-cai");
    std::fs::create_dir_all(&cai_dir).unwrap();

    // Run rough version first -> current points to v1, latest must NOT exist.
    let rough_path = world.dir.join("rough.json");
    let rough_ord = json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_STORY,
        "work": "hearth-arc",
        "zone": Zone::Private,
        "rough": true,
        "brief": {
            "title": "Hearth stone",
            "premise": "A baker hides a crack until market eve.",
            "written": {
                "title": "Hearth stone",
                "premise": "A baker hides a crack until market eve.",
                "beats": [
                    { "id": "crack", "title": "Crack", "turn": "inciting", "picture": "Tray", "prose": "Rough beat one." }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        },
        "requestedAt": "2026-12-28T20:00:00.000Z[Europe/Zurich]"
    });
    std::fs::write(
        &rough_path,
        serde_json::to_string_pretty(&rough_ord).unwrap(),
    )
    .unwrap();

    let r_out = Command::new(&bin)
        .args([
            "run",
            "--order",
            rough_path.to_str().unwrap(),
            "--store",
            world.dir.to_str().unwrap(),
            "--door",
            bundle_path.to_str().unwrap(),
            "--cai",
            cai_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        r_out.status.success(),
        "rough run failed: {}",
        String::from_utf8_lossy(&r_out.stderr)
    );
    assert!(world.dir.join("works/hearth-arc/current").exists());
    assert!(!world.dir.join("works/hearth-arc/latest").exists());

    let list_out = Command::new(&bin)
        .args(["list", "--store", world.dir.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(list_out.status.success());
    let list_json: Value = serde_json::from_slice(&list_out.stdout).unwrap();
    assert_eq!(list_json["works"][0]["name"], "hearth-arc");
}

#[test]
fn cli_forwards_version_flags_via_run_generator() {
    assert!(cgs::cli::is_generator_command("--version"));
    assert!(cgs::cli::is_generator_command("-V"));
    assert!(cgs::cli::is_generator_command("run"));
    assert!(cgs::cli::is_generator_command("declaration"));
    assert!(!cgs::cli::is_generator_command("schema"));

    let bin = cgss_bin();
    for flag in ["--version", "-V"] {
        let out = Command::new(&bin).arg(flag).output().unwrap();
        assert!(out.status.success(), "{flag} failed: {:?}", out);
        assert!(out.stderr.is_empty(), "{flag} stderr not empty");
        let line = String::from_utf8(out.stdout).unwrap();
        assert!(
            line.starts_with("cgss 0.1.0"),
            "{flag} unexpected version line: {line:?}"
        );
    }

    let bad = Command::new(&bin)
        .args(["--version", "extra"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}
