use std::collections::BTreeMap;
use std::path::Path;

use cgs::chain::ChainFile;
use cgs::descriptions::Uses;
use cgs::door::{Bundle, CommandDoor};
use cgs::kit;
use cgs::models::{Execution, FileCai, ModelAnswer, ModelFile, ModelRequest, Models, Wait};
use cgs::noun::PersonNote;
use cgs::store::{OrderState, Store};
use cgss::brief::{KIND_STORY, StoryBrief};
use cgss::generator::{Story, USES_TOML};
use cgss::plan;
use cgss::prompt;
use cgss::style::ResolvedDescription;
use serde_json::{Map, Value, json};

use crate::common::{StaticDoor, World, bundle_from_entries, entry_json, make_order};

fn full_story_fields() -> Map<String, Value> {
    serde_json::from_value(json!({
        "character": ["taut", "humane"],
        "signature": "A cracked hearth betrays the baker before she speaks.",
        "never": ["never turn Tomas into a rival"],
        "characters": ["Mara: proud baker", "Tomas: apprentice"],
        "conflict": "Pride against a cracked stone",
        "stakes": "Shop standing on market day",
        "change": "Mara admits the flaw and rebuilds",
        "grounding": "invented",
        "setting": "Mountain bakehouse in late autumn",
        "audience": "General reader new to craft baking",
        "theme": "Repair begins with telling the truth",
        "genre": ["parable", "drama"],
        "motifs": ["cracked stone", "scorched crust"],
        "arc": "three-act",
        "opening": "detail-reveal",
        "chronology": "linear",
        "focalization": "internal-single",
        "focalizer": "Mara",
        "narrator": "outside",
        "teller": "chronicler",
        "ending": "resolved"
    }))
    .unwrap()
}

fn full_story_parts() -> Value {
    json!([{
        "id": "crack",
        "about": "Scorched loaves appear before dawn",
        "level": "full",
        "fields": [
            { "id": "turn", "value": "inciting", "level": "full", "about": "turn" },
            { "id": "who", "value": ["Mara", "Tomas"], "level": "full", "about": "who" },
            { "id": "goal", "value": "Get bread to market", "level": "full", "about": "goal" },
            { "id": "obstacle", "value": "Heat leaks from the crack", "level": "full", "about": "obstacle" },
            { "id": "outcome", "value": "Mara hides the burnt tray", "level": "full", "about": "outcome" },
            { "id": "picture", "value": "Charred loaf bottoms scraped onto an iron tray", "level": "full", "about": "picture" },
            { "id": "feel", "value": "tight tension", "level": "full", "about": "feel" },
            { "id": "viewer-knows", "value": "Reader sees the crack Mara hides", "level": "full", "about": "viewer-knows" },
            { "id": "plotline", "value": "bakery", "level": "full", "about": "plotline" },
            { "id": "place", "value": "bakehouse", "level": "full", "about": "place" },
            { "id": "time", "value": "before dawn", "level": "full", "about": "time" },
            { "id": "part-focalizer", "value": "Mara", "level": "full", "about": "part-focalizer" },
            { "id": "part-teller", "value": "outside voice", "level": "full", "about": "part-teller" }
        ]
    }])
}

fn full_tone_fields() -> Map<String, Value> {
    serde_json::from_value(json!({
        "character": ["clear", "grounded"],
        "signature": "Short active clauses with concrete verbs.",
        "never": ["never use cliché openers"],
        "formality": "neutral",
        "warmth": "warm",
        "enthusiasm": "matter-of-fact",
        "respect": "candid",
        "directness": "direct",
        "certainty": "balanced",
        "speaker": "impersonal",
        "reader": "impersonal",
        "address-form": "familiar",
        "language-tag": "en-GB",
        "written-for": "prose",
        "sentence-structure": "paratactic",
        "sentence-rhythm": "steady",
        "sentence-length": 14,
        "paragraph-length": 3,
        "grammatical-voice": "active",
        "tense": "past",
        "vocabulary": "everyday",
        "concreteness": "concrete",
        "figurative-language": "light",
        "contractions": "never",
        "prefer-words": ["utilize -> use"],
        "aside-marks": ["none"],
        "heading-case": "sentence",
        "list-use": "prose-only",
        "emphasis": ["none"],
        "exclamation-marks": "never",
        "emoji": "never"
    }))
    .unwrap()
}

fn full_brand_fields() -> Map<String, Value> {
    serde_json::from_value(json!({
        "character": ["honest", "practical"],
        "signature": "Visible chisel marks on unpainted brick.",
        "never": ["never boast about shortcuts"],
        "display-name": "Hearth & Kiln",
        "slogan": "Warmth kept true.",
        "short-name": "HK"
    }))
    .unwrap()
}

fn full_outline_fields() -> Map<String, Value> {
    serde_json::from_value(json!({
        "character": ["lean", "sequential"],
        "signature": "Delay the verdict until the cracked stone splits aloud.",
        "never": ["never start with an epilogue"],
        "aim": "inform",
        "progression": "problem-solution",
        "flow": "linear"
    }))
    .unwrap()
}

fn full_outline_parts() -> Value {
    json!([{
        "id": "slot-1",
        "about": "Opening friction",
        "level": "full",
        "fields": [
            { "id": "role", "value": "problem", "level": "full", "about": "role" }
        ]
    }])
}

fn compile_snapshot(
    brand_fields: &Map<String, Value>,
    story_fields: &Map<String, Value>,
    story_parts: &Value,
    outline_fields: &Map<String, Value>,
    outline_parts: &Value,
    tone_fields: &Map<String, Value>,
    words: &[PersonNote],
) -> (ResolvedDescription, plan::StoryPlan, String) {
    let mut entries = Map::new();
    entries.insert(
        "brand".to_owned(),
        entry_json(
            "cdsb",
            "full",
            Value::Object(brand_fields.clone()),
            json!([]),
            json!([{ "level": "full", "path": "entries/full/words.md", "text": "Keep brand humble." }]),
            json!([]),
        ),
    );
    entries.insert(
        "story".to_owned(),
        entry_json(
            "cdss",
            "full",
            Value::Object(story_fields.clone()),
            story_parts.clone(),
            json!([{ "level": "full", "path": "entries/full/words.md", "text": "Keep subtext quiet." }]),
            json!([]),
        ),
    );
    entries.insert(
        "outline".to_owned(),
        entry_json(
            "cdso",
            "full",
            Value::Object(outline_fields.clone()),
            outline_parts.clone(),
            json!([{ "level": "full", "path": "entries/full/words.md", "text": "Tighten exits." }]),
            json!([]),
        ),
    );
    entries.insert(
        "tone".to_owned(),
        entry_json(
            "cdst",
            "full",
            Value::Object(tone_fields.clone()),
            json!([]),
            json!([{ "level": "full", "path": "entries/full/words.md", "text": "Prefer Saxon verbs." }]),
            json!([]),
        ),
    );
    let bundle = Bundle::from_value(bundle_from_entries(entries)).unwrap();
    let view_map = bundle
        .entries()
        .iter()
        .map(|(cat, le)| {
            (
                cat.clone(),
                cgs::descriptions::EntryView {
                    category: cat.clone(),
                    piece: le.piece.clone(),
                    commit: le.commit.clone(),
                    digest: le.digest.clone(),
                    asked: le.asked.clone(),
                    resolved: le.resolved.clone(),
                    about: le.about.clone(),
                    state: le.state,
                    fallbacks: le.fallbacks.clone(),
                    fields: le.fields.clone(),
                    parts: le.parts.clone(),
                    words: le.words.clone(),
                    examples: Vec::new(),
                    references: BTreeMap::new(),
                },
            )
        })
        .collect();
    let desc = ResolvedDescription::from_entries(&view_map, None).unwrap();
    let brief = StoryBrief::from_map(
        json!({
            "title": "Test story",
            "premise": "A test premise.",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    let p = plan::build_plan(&brief, &desc, words, false, None);
    let compiled = prompt::compile(&brief, &p, &desc, words, None, &[], None, None);
    (desc, p, compiled)
}

#[test]
fn every_followed_cds_field_changes_prompt_or_plan() {
    let uses = Uses::from_toml(USES_TOML).unwrap();
    let base_brand = full_brand_fields();
    let base_story = full_story_fields();
    let base_parts = full_story_parts();
    let base_outline = full_outline_fields();
    let base_outline_parts = full_outline_parts();
    let base_tone = full_tone_fields();
    let (base_desc, base_plan, base_prompt) = compile_snapshot(
        &base_brand,
        &base_story,
        &base_parts,
        &base_outline,
        &base_outline_parts,
        &base_tone,
        &[],
    );

    assert_eq!(base_desc.used_fields["brand"].len(), 6);
    assert_eq!(base_desc.used_fields["story"].len(), 34);
    assert_eq!(base_desc.used_fields["outline"].len(), 7);
    assert_eq!(base_desc.used_fields["tone"].len(), 31);
    assert!(base_desc.not_followed.is_empty());

    let brand_mutations: Vec<(&str, Value)> = vec![
        ("character", json!(["brisk", "frank"])),
        ("signature", json!("Copper rivet on dark canvas.")),
        ("never", json!(["never use slang"])),
        ("display-name", json!("Forge Foundry")),
        ("slogan", json!("Built once, kept true.")),
        ("short-name", json!("FF")),
    ];
    for (fid, new_val) in &brand_mutations {
        let mut b = base_brand.clone();
        b.insert((*fid).to_owned(), new_val.clone());
        let (_, p2, pr2) = compile_snapshot(
            &b,
            &base_story,
            &base_parts,
            &base_outline,
            &base_outline_parts,
            &base_tone,
            &[],
        );
        assert!(
            pr2 != base_prompt || p2 != base_plan,
            "mutating brand.{fid} changed neither prompt nor plan"
        );
    }

    let outline_mutations: Vec<(&str, Value)> = vec![
        ("character", json!(["clipped", "dense"])),
        ("signature", json!("Reveal the flaw in the opening image.")),
        ("never", json!(["never withhold the stake past act one"])),
        ("aim", json!("persuade")),
        ("progression", json!("chronological")),
        ("flow", json!("branching")),
    ];
    for (fid, new_val) in &outline_mutations {
        let mut o = base_outline.clone();
        o.insert((*fid).to_owned(), new_val.clone());
        let (_, p2, pr2) = compile_snapshot(
            &base_brand,
            &base_story,
            &base_parts,
            &o,
            &base_outline_parts,
            &base_tone,
            &[],
        );
        assert!(
            pr2 != base_prompt || p2 != base_plan,
            "mutating outline.{fid} changed neither prompt nor plan"
        );
    }
    let mut o_parts = base_outline_parts.clone();
    o_parts[0]["fields"][0]["value"] = json!("proof");
    let (_, p2, pr2) = compile_snapshot(
        &base_brand,
        &base_story,
        &base_parts,
        &base_outline,
        &o_parts,
        &base_tone,
        &[],
    );
    assert!(
        pr2 != base_prompt || p2 != base_plan,
        "mutating outline part role changed neither prompt nor plan"
    );

    let story_mutations: Vec<(&str, Value)> = vec![
        ("character", json!(["bleak", "sparse"])),
        ("signature", json!("A broken clock ticks backward.")),
        ("never", json!(["never add a rescue"])),
        ("characters", json!(["Eva: clockmaker"])),
        ("conflict", json!("Memory against a broken chime")),
        ("stakes", json!("Town clock misses noon")),
        ("change", json!("Eva replaces the gear")),
        ("grounding", json!("factual")),
        ("setting", json!("Harbour tower in winter")),
        ("audience", json!("Horology students")),
        ("theme", json!("Precision needs patience")),
        ("genre", json!(["mystery"])),
        ("motifs", json!(["brass gear"])),
        ("arc", json!("kishotenketsu")),
        ("opening", json!("inside-action")),
        ("chronology", json!("in-medias-res")),
        ("focalization", json!("external")),
        ("focalizer", json!("Tomas")),
        ("narrator", json!("participant")),
        ("teller", json!("Mara")),
        ("ending", json!("bittersweet")),
    ];
    for (fid, new_val) in &story_mutations {
        let mut s = base_story.clone();
        s.insert((*fid).to_owned(), new_val.clone());
        let (_, p2, pr2) = compile_snapshot(
            &base_brand,
            &s,
            &base_parts,
            &base_outline,
            &base_outline_parts,
            &base_tone,
            &[],
        );
        assert!(
            pr2 != base_prompt || p2 != base_plan,
            "mutating story.{fid} changed neither prompt nor plan"
        );
    }

    let part_mutations: Vec<(&str, Value)> = vec![
        ("turn", json!("climax")),
        ("who", json!(["Tomas"])),
        ("goal", json!("Confront the baker")),
        ("obstacle", json!("Shutters are bolted")),
        ("outcome", json!("Stone cracks cleanly")),
        ("picture", json!("Soot spills across the apron")),
        ("feel", json!("sharp relief")),
        ("viewer-knows", json!("Tomas already knows")),
        ("plotline", json!("apprentice")),
        ("place", json!("courtyard")),
        ("time", json!("noon")),
        ("part-focalizer", json!("Tomas")),
        ("part-teller", json!("Tomas")),
    ];
    for (fid, new_val) in &part_mutations {
        let mut parts = base_parts.clone();
        let fields = parts[0]["fields"].as_array_mut().unwrap();
        let f = fields.iter_mut().find(|x| x["id"] == *fid).unwrap();
        f["value"] = new_val.clone();
        let (_, p2, pr2) = compile_snapshot(
            &base_brand,
            &base_story,
            &parts,
            &base_outline,
            &base_outline_parts,
            &base_tone,
            &[],
        );
        assert!(
            pr2 != base_prompt || p2 != base_plan,
            "mutating story part field {fid} changed neither prompt nor plan"
        );
    }

    let tone_mutations: Vec<(&str, Value)> = vec![
        ("character", json!(["terse", "austere"])),
        ("signature", json!("Fragments clipped to essentials.")),
        ("never", json!(["never use passive filler"])),
        ("formality", json!("formal")),
        ("warmth", json!("detached")),
        ("enthusiasm", json!("measured")),
        ("respect", json!("deferential")),
        ("directness", json!("terse")),
        ("certainty", json!("assertive")),
        ("speaker", json!("first-singular")),
        ("reader", json!("second-person")),
        ("address-form", json!("polite")),
        ("language-tag", json!("en-US")),
        ("written-for", json!("spoken")),
        ("sentence-structure", json!("hypotactic")),
        ("sentence-rhythm", json!("varied")),
        ("sentence-length", json!(20)),
        ("paragraph-length", json!(5)),
        ("grammatical-voice", json!("passive")),
        ("tense", json!("present")),
        ("vocabulary", json!("literary")),
        ("concreteness", json!("abstract")),
        ("figurative-language", json!("figurative")),
        ("contractions", json!("preferred")),
        ("prefer-words", json!(["commence -> begin"])),
        ("aside-marks", json!(["parentheses"])),
        ("heading-case", json!("title-ap")),
        ("list-use", json!("selective")),
        ("emphasis", json!(["italics"])),
        ("exclamation-marks", json!("rare")),
        ("emoji", json!("rare")),
    ];
    for (fid, new_val) in &tone_mutations {
        let mut t = base_tone.clone();
        t.insert((*fid).to_owned(), new_val.clone());
        let (_, p2, pr2) = compile_snapshot(
            &base_brand,
            &base_story,
            &base_parts,
            &base_outline,
            &base_outline_parts,
            &t,
            &[],
        );
        assert!(
            pr2 != base_prompt || p2 != base_plan,
            "mutating tone.{fid} changed neither prompt nor plan"
        );
    }

    // Confirm we tested every single field declared in uses.toml.
    let tested_brand: Vec<&str> = brand_mutations.iter().map(|(k, _)| *k).collect();
    for k in uses.category["brand"].keys() {
        assert!(tested_brand.contains(&k.as_str()), "untested brand.{k}");
    }
    let tested_story: Vec<&str> = story_mutations
        .iter()
        .chain(&part_mutations)
        .map(|(k, _)| *k)
        .collect();
    for k in uses.category["story"].keys() {
        assert!(tested_story.contains(&k.as_str()), "untested story.{k}");
    }
    let tested_outline: Vec<&str> = outline_mutations
        .iter()
        .map(|(k, _)| *k)
        .chain(std::iter::once("role"))
        .collect();
    for k in uses.category["outline"].keys() {
        assert!(tested_outline.contains(&k.as_str()), "untested outline.{k}");
    }
    let tested_tone: Vec<&str> = tone_mutations.iter().map(|(k, _)| *k).collect();
    for k in uses.category["tone"].keys() {
        assert!(tested_tone.contains(&k.as_str()), "untested tone.{k}");
    }
}

#[test]
fn example_overrides_steer_prompt_without_corrupting_enum_values() {
    let mut entries = Map::new();
    entries.insert(
        "story".to_owned(),
        json!({
            "piece": "cdss",
            "commit": "4444444444444444444444444444444444444444",
            "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "asked": "story-ex",
            "resolved": "story-ex",
            "about": "Story with example overrides",
            "state": "agreed",
            "fields": [
                {
                    "id": "grounding",
                    "value": null,
                    "level": "full",
                    "about": "grounding",
                    "example": {
                        "id": "ex-field-guide",
                        "level": "full",
                        "note": "keep chronological repair logs visible"
                    }
                }
            ],
            "parts": [],
            "words": [],
            "examples": []
        }),
    );
    let bundle = Bundle::from_value(bundle_from_entries(entries)).unwrap();
    let mut view_map = BTreeMap::new();
    let le = bundle.entries().get("story").unwrap();
    view_map.insert(
        "story".to_owned(),
        cgs::descriptions::EntryView {
            category: "story".to_owned(),
            piece: le.piece.clone(),
            commit: le.commit.clone(),
            digest: le.digest.clone(),
            asked: le.asked.clone(),
            resolved: le.resolved.clone(),
            about: le.about.clone(),
            state: le.state,
            fallbacks: le.fallbacks.clone(),
            fields: le.fields.clone(),
            parts: le.parts.clone(),
            words: le.words.clone(),
            examples: Vec::new(),
            references: BTreeMap::new(),
        },
    );
    let desc = ResolvedDescription::from_entries(&view_map, None).unwrap();
    assert!(desc.used_fields["story"].contains(&"grounding".to_owned()));
    assert!(
        desc.story
            .example_overrides
            .get("grounding")
            .unwrap()
            .contains("ex-field-guide")
    );
    assert!(desc.story.grounding.is_none());
    let brief = StoryBrief::from_map(
        json!({
            "title": "T",
            "premise": "P",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    let p = plan::build_plan(&brief, &desc, &[], false, None);
    let compiled = prompt::compile(&brief, &p, &desc, &[], None, &[], None, None);
    assert!(compiled.contains("ex-field-guide"));
    assert!(!compiled.contains("- Grounding:"));
}

#[test]
fn per_part_example_overrides_stay_scoped_per_part_and_drop_on_invalid_part_field() {
    let mut entries = Map::new();
    entries.insert(
        "story".to_owned(),
        json!({
            "piece": "cdss",
            "commit": "4444444444444444444444444444444444444444",
            "digest": "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
            "asked": "two-parts-ex",
            "resolved": "two-parts-ex",
            "about": "Two parts with per-part picture examples",
            "state": "agreed",
            "fields": [],
            "parts": [
                {
                    "id": "crack",
                    "about": "Part 1",
                    "level": "full",
                    "fields": [{
                        "id": "picture",
                        "value": null,
                        "level": "full",
                        "about": "picture",
                        "example": { "id": "ex-1", "level": "full", "note": "soot on tray" }
                    }]
                },
                {
                    "id": "rebuild",
                    "about": "Part 2",
                    "level": "full",
                    "fields": [{
                        "id": "picture",
                        "value": null,
                        "level": "full",
                        "about": "picture",
                        "example": { "id": "ex-2", "level": "full", "note": "open shutters" }
                    }]
                }
            ],
            "words": [],
            "examples": []
        }),
    );
    let bundle = Bundle::from_value(bundle_from_entries(entries.clone())).unwrap();
    let le = bundle.entries().get("story").unwrap();
    let mut views = BTreeMap::new();
    views.insert(
        "story".to_owned(),
        cgs::descriptions::EntryView {
            category: "story".to_owned(),
            piece: le.piece.clone(),
            commit: le.commit.clone(),
            digest: le.digest.clone(),
            asked: le.asked.clone(),
            resolved: le.resolved.clone(),
            about: le.about.clone(),
            state: le.state,
            fallbacks: le.fallbacks.clone(),
            fields: le.fields.clone(),
            parts: le.parts.clone(),
            words: Vec::new(),
            examples: Vec::new(),
            references: BTreeMap::new(),
        },
    );
    let desc = ResolvedDescription::from_entries(&views, None).unwrap();
    assert!(desc.story.parts[0].example_overrides["picture"].contains("ex-1"));
    assert!(desc.story.parts[1].example_overrides["picture"].contains("ex-2"));

    let brief = StoryBrief::from_map(
        json!({
            "title": "T",
            "premise": "P",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    let p = plan::build_plan(&brief, &desc, &[], false, None);
    let compiled = prompt::compile(&brief, &p, &desc, &[], None, &[], None, None);
    assert!(
        compiled.contains("ex-1") && compiled.contains("ex-2"),
        "{compiled}"
    );

    // If part 2 sets an invalid `picture = 123`, `picture` drops into `not_followed` and clears
    // part 1's `picture` override cleanly too.
    let mut bad_entries = entries;
    bad_entries["story"]["parts"][1]["fields"][0] =
        json!({ "id": "picture", "value": 123, "level": "full", "about": "picture" });
    let bad_bundle = Bundle::from_value(bundle_from_entries(bad_entries)).unwrap();
    let bad_le = bad_bundle.entries().get("story").unwrap();
    views.insert(
        "story".to_owned(),
        cgs::descriptions::EntryView {
            category: "story".to_owned(),
            piece: bad_le.piece.clone(),
            commit: bad_le.commit.clone(),
            digest: bad_le.digest.clone(),
            asked: bad_le.asked.clone(),
            resolved: bad_le.resolved.clone(),
            about: bad_le.about.clone(),
            state: bad_le.state,
            fallbacks: bad_le.fallbacks.clone(),
            fields: bad_le.fields.clone(),
            parts: bad_le.parts.clone(),
            words: Vec::new(),
            examples: Vec::new(),
            references: BTreeMap::new(),
        },
    );
    let bad_desc = ResolvedDescription::from_entries(&views, None).unwrap();
    assert!(
        bad_desc
            .not_followed
            .iter()
            .any(|n| n.category == "story" && n.field == "picture")
    );
    assert!(
        !bad_desc
            .used_fields
            .get("story")
            .is_some_and(|fields| fields.contains(&"picture".to_owned()))
    );
    assert!(
        !bad_desc.story.parts[0]
            .example_overrides
            .contains_key("picture")
    );
}

#[test]
#[ignore = "requires CDS_DOOR_BIN and CDS_PIECES_DIR"]
fn cds_door_binary_loads_story_arc_categories_when_configured() {
    let bin = std::env::var("CDS_DOOR_BIN").expect("CDS_DOOR_BIN must be set");
    let pieces = std::env::var("CDS_PIECES_DIR").expect("CDS_PIECES_DIR must be set");
    assert!(
        Path::new(&bin).is_file(),
        "missing CDS_DOOR_BIN file: {bin}"
    );
    assert!(
        Path::new(&pieces).is_dir(),
        "missing CDS_PIECES_DIR directory: {pieces}"
    );

    let world = World::new("real-cds-door");
    let door = CommandDoor::new(&bin).with_pieces(&pieces);
    let ex_dir = world.dir.join("cai-unused");
    let cai = FileCai::new(&ex_dir, Wait::NowAnyTier);

    let mut ord = make_order(
        KIND_STORY,
        json!({
            "title": "The cracked hearth stone",
            "premise": "A proud baker hides a crack until market eve forces an open rebuild.",
            "written": {
                "title": "The cracked hearth stone",
                "premise": "A proud baker hides a crack until market eve forces an open rebuild.",
                "beats": [
                    {
                        "id": "crack",
                        "title": "Scorched undersides",
                        "turn": "inciting",
                        "picture": "Charred loaf bottoms scraped onto a tray.",
                        "prose": "Mara scrapes six burnt crusts into a tin."
                    },
                    {
                        "id": "rebuild",
                        "title": "Open shutters",
                        "turn": "climax",
                        "picture": "Stone splits across the middle.",
                        "prose": "Mara unbolts the street shutters and calls Tomas in."
                    }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord.work = Some("live-door-arc".to_owned());

    let mut env = world.env(&ord, &door);
    env.models = Some(&cai);
    let out = kit::run(&Story, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made);

    let chain_path = world.dir.join("works/live-door-arc/versions/1/chain.toml");
    let chain = ChainFile::from_toml(&std::fs::read_to_string(&chain_path).unwrap()).unwrap();
    let sources: Vec<&str> = chain
        .layers
        .design
        .iter()
        .map(|l| l.source.as_str())
        .collect();
    assert!(sources.contains(&"cdsb"), "{sources:?}");
    assert!(sources.contains(&"cdss"), "{sources:?}");
    assert!(sources.contains(&"cdso"), "{sources:?}");
    assert!(sources.contains(&"cdst"), "{sources:?}");
}

#[test]
fn example_override_on_unfollowed_field_stays_in_not_followed() {
    let world = World::new("cds-unfollowed-examples");
    let mut entries = Map::new();
    entries.insert(
        "brand".to_owned(),
        json!({
            "piece": "cdsb",
            "commit": "4444444444444444444444444444444444444444",
            "digest": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "asked": "brand-ex",
            "resolved": "brand-ex",
            "about": "Brand with example on unfollowed colour field",
            "state": "agreed",
            "fields": [
                { "id": "display-name", "value": "Hearth & Kiln", "level": "full", "about": "name" },
                {
                    "id": "accent",
                    "value": null,
                    "level": "full",
                    "about": "accent colour",
                    "example": { "id": "ex-accent", "level": "full", "note": "terracotta band" }
                }
            ],
            "parts": [],
            "words": [],
            "examples": []
        }),
    );
    entries.insert(
        "tone".to_owned(),
        json!({
            "piece": "cdst",
            "commit": "4444444444444444444444444444444444444444",
            "digest": "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "asked": "tone-ex",
            "resolved": "tone-ex",
            "about": "Tone with example on unfollowed rhyme field",
            "state": "agreed",
            "fields": [
                { "id": "formality", "value": "neutral", "level": "full", "about": "formality" },
                {
                    "id": "rhyme",
                    "value": null,
                    "level": "full",
                    "about": "rhyme scheme",
                    "example": { "id": "ex-rhyme", "level": "full", "note": "AABB couplets" }
                }
            ],
            "parts": [],
            "words": [],
            "examples": []
        }),
    );
    let door = StaticDoor(bundle_from_entries(entries));

    let mut ord = make_order(
        KIND_STORY,
        json!({
            "title": "Hearth stone",
            "premise": "A baker repairs a cracked stone.",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord.work = Some("unfollowed-ex".to_owned());
    ord.entries
        .insert("brand".to_owned(), "brand-ex".to_owned());
    ord.entries.insert("tone".to_owned(), "tone-ex".to_owned());

    let models = PromptCapturingModels(std::cell::RefCell::new(None));
    let mut env = world.env(&ord, &door);
    env.models = Some(&models);
    let out = kit::run(&Story, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made);

    let nf_fields: Vec<(&str, &str)> = out
        .not_followed
        .iter()
        .map(|n| (n.category.as_str(), n.field.as_str()))
        .collect();
    assert!(nf_fields.contains(&("brand", "accent")), "{nf_fields:?}");
    assert!(nf_fields.contains(&("tone", "rhyme")), "{nf_fields:?}");

    let prompt_txt = models.0.borrow().clone().unwrap();
    assert!(!prompt_txt.contains("ex-accent"), "{prompt_txt}");
    assert!(!prompt_txt.contains("ex-rhyme"), "{prompt_txt}");
    assert!(prompt_txt.contains("Hearth & Kiln"), "{prompt_txt}");
}

struct PromptCapturingModels(std::cell::RefCell<Option<String>>);

impl Models for PromptCapturingModels {
    fn exchange(&self) -> String {
        "capture".to_owned()
    }

    fn call(&self, request: &ModelRequest) -> cgs::Result<Option<ModelAnswer>> {
        *self.0.borrow_mut() = Some(request.brief.clone());
        let body = json!({
            "title": "Hearth stone",
            "premise": "A baker repairs a cracked stone.",
            "grounding": "invented",
            "beats": [
                {
                    "id": "crack",
                    "title": "Scorched undersides",
                    "turn": "inciting",
                    "picture": "Charred loaf bottoms scraped onto a tray.",
                    "motifsUsed": ["cracked stone", "scorched crust"],
                    "prose": "Mara scrapes the scorched crust from six loaves beside the cracked stone before dawn."
                },
                {
                    "id": "rebuild",
                    "title": "Open shutters",
                    "turn": "climax",
                    "picture": "Mara unbolts the street shutters and calls Tomas in.",
                    "motifsUsed": ["cracked stone"],
                    "prose": "Mara unbolts the street shutters at noon and hands Tomas the cold iron chisel."
                }
            ]
        });
        Ok(Some(ModelAnswer {
            job_id: "job-cap".to_owned(),
            execution: Execution::Completed,
            failure_class: "none".to_owned(),
            retry_after: None,
            maker: Some("maker".to_owned()),
            model: Some("model-x".to_owned()),
            files: vec![ModelFile {
                bytes: serde_json::to_vec(&body).unwrap(),
                media_type: Some("application/json".to_owned()),
                ..ModelFile::default()
            }],
            usage: Map::new(),
            cost: None,
            execution_reason: None,
        }))
    }
}

#[test]
fn unfollowed_fields_reported_and_person_words_win() {
    let world = World::new("cds-not-followed-and-words");
    let mut tone_fields = full_tone_fields();
    // Unfollowed lyric fields + unsupported written-for = "sung"
    tone_fields.insert("line-syllables".to_owned(), json!([6, 10]));
    tone_fields.insert("rhyme".to_owned(), json!("end"));
    tone_fields.insert("written-for".to_owned(), json!("sung"));

    let mut brand_fields = full_brand_fields();
    brand_fields.insert("accent".to_owned(), json!("#b5442a"));
    brand_fields.insert("ground".to_owned(), json!("#fbf8f3"));

    let mut outline_fields = full_outline_fields();
    outline_fields.insert("unit".to_owned(), json!("words"));
    outline_fields.insert("size".to_owned(), json!([400, 600]));

    let mut entries = Map::new();
    entries.insert(
        "brand".to_owned(),
        entry_json(
            "cdsb",
            "hearth-brand",
            Value::Object(brand_fields),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    entries.insert(
        "story".to_owned(),
        entry_json(
            "cdss",
            "hearth",
            Value::Object(full_story_fields()),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    entries.insert(
        "outline".to_owned(),
        entry_json(
            "cdso",
            "hearth-outline",
            Value::Object(outline_fields),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    entries.insert(
        "tone".to_owned(),
        entry_json(
            "cdst",
            "lyric-like",
            Value::Object(tone_fields),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    let door = StaticDoor(bundle_from_entries(entries));

    let mut ord = make_order(
        KIND_STORY,
        json!({
            "title": "Hearth stone",
            "premise": "A baker repairs a cracked stone.",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord.work = Some("words-priority".to_owned());
    ord.entries
        .insert("brand".to_owned(), "hearth-brand".to_owned());
    ord.entries.insert("story".to_owned(), "hearth".to_owned());
    ord.entries
        .insert("outline".to_owned(), "hearth-outline".to_owned());
    ord.entries
        .insert("tone".to_owned(), "lyric-like".to_owned());
    ord.words = Some("Keep Tomas silent until the very last line.".to_owned());

    let models = PromptCapturingModels(std::cell::RefCell::new(None));
    let mut env = world.env(&ord, &door);
    env.models = Some(&models);

    let out = kit::run(&Story, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made);

    let nf_fields: Vec<(&str, &str)> = out
        .not_followed
        .iter()
        .map(|n| (n.category.as_str(), n.field.as_str()))
        .collect();
    assert!(nf_fields.contains(&("brand", "accent")), "{nf_fields:?}");
    assert!(nf_fields.contains(&("brand", "ground")), "{nf_fields:?}");
    assert!(nf_fields.contains(&("outline", "unit")), "{nf_fields:?}");
    assert!(nf_fields.contains(&("outline", "size")), "{nf_fields:?}");
    assert!(
        nf_fields.contains(&("tone", "line-syllables")),
        "{nf_fields:?}"
    );
    assert!(nf_fields.contains(&("tone", "rhyme")), "{nf_fields:?}");
    assert!(
        nf_fields.contains(&("tone", "written-for")),
        "{nf_fields:?}"
    );
    let wf_reason = out
        .not_followed
        .iter()
        .find(|n| n.field == "written-for")
        .unwrap()
        .reason
        .as_deref()
        .unwrap();
    assert!(wf_reason.contains("sung"), "{wf_reason}");

    let captured_prompt = models.0.borrow().clone().unwrap();
    assert!(captured_prompt.contains("the person's words win"));
    assert!(captured_prompt.contains("Keep Tomas silent until the very last line."));

    let chain = world
        .store
        .chain_of(out.creations[0].creation, out.creations[0].version)
        .unwrap()
        .unwrap();
    assert!(chain.person_words.len() == 1);
    assert_eq!(
        chain.person_words[0].text,
        "Keep Tomas silent until the very last line."
    );
}
