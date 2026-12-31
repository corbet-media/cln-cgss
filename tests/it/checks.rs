use cgs::chain::{ChainFile, Step};
use cgs::descriptions::OpenCheck;
use cgs::door::FileDoor;
use cgs::kit::{self, Generator, Made, MadeOutput, Make};
use cgs::models::{FileCai, Wait};
use cgs::noun::{By, Declaration, Mark, MarkKind, MarkPosition, Order, Rights};
use cgs::reason::CheckStatus;
use cgs::store::OrderState;
use cgss::brief::KIND_STORY;
use cgss::checks;
use cgss::generator::Story;
use serde_json::{Map, Value, json};

use crate::common::{
    StaticDoor, World, bundle_from_entries, entry_json, make_order, write_bundle_file,
};

fn failed_checks(world: &World, work: &str) -> Vec<String> {
    let chain_path = world
        .dir
        .join(format!("works/{work}/versions/1/chain.toml"));
    let chain_txt = std::fs::read_to_string(&chain_path)
        .unwrap_or_else(|e| panic!("missing {}: {e}", chain_path.display()));
    let chain = ChainFile::from_toml(&chain_txt).unwrap();
    chain
        .step
        .iter()
        .filter_map(|s| match s {
            Step::Check { checks, .. } => Some(checks.iter()),
            _ => None,
        })
        .flatten()
        .filter(|c| c.effective_status() == CheckStatus::Failed)
        .map(|c| c.check.clone())
        .collect()
}

fn run_written_with_tone(
    world: &World,
    work: &str,
    tone_fields: Value,
    beats: Value,
    rough: bool,
) -> kit::Outcome {
    let mut entries = Map::new();
    entries.insert(
        "tone".to_owned(),
        entry_json(
            "cdst",
            "tone-test",
            tone_fields,
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    let door = StaticDoor(bundle_from_entries(entries));
    let mut ord: Order = make_order(
        KIND_STORY,
        json!({
            "title": "The cracked hearth stone",
            "premise": "A baker repairs a cracked stone.",
            "written": {
                "title": "The cracked hearth stone",
                "premise": "A baker repairs a cracked stone.",
                "beats": beats
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord.work = Some(work.to_owned());
    ord.entries
        .insert("tone".to_owned(), "tone-test".to_owned());
    ord.rough = rough;

    let ex = world.dir.join(format!("cai-{work}"));
    let cai = FileCai::new(&ex, Wait::NowAnyTier);
    let mut env = world.env(&ord, &door);
    env.models = Some(&cai);
    kit::run(&Story, &ord, &env).unwrap()
}

#[test]
fn tone_code_checks_catch_violations_and_pass_compliant_prose() {
    let world = World::new("checks-code");

    // 1. Failing cases for every tone code check (plus all 4 heading-case modes & Unicode safety):
    let bad_cases: [(&str, Value, Value, &str); 21] = [
        (
            "bad-lang-gb-with-stopwords",
            json!({ "language-tag": "en-GB" }),
            json!([
                { "id": "b1", "title": "Color test", "turn": "inciting", "picture": "Tray", "prose": "The baker checked the gray color of the ash and the flavor of the rye loaf." },
                { "id": "b2", "title": "Center test", "turn": "climax", "picture": "Stone", "prose": "In the center of the hearth the stone split under the morning heat." }
            ]),
            "s.language_tag",
        ),
        (
            "bad-lang-gb-zero-stopwords",
            json!({ "language-tag": "en-GB" }),
            json!([
                { "id": "b1", "title": "Sparse", "turn": "inciting", "picture": "Tray", "prose": "Red color, pale gray fiber, warm harbor air." },
                { "id": "b2", "title": "More", "turn": "climax", "picture": "Stone", "prose": "Quick honor, bright humor, neat center brick line." }
            ]),
            "s.language_tag",
        ),
        (
            "bad-sent-len",
            json!({ "sentence-length": 15 }),
            json!([
                { "id": "b1", "title": "Short", "turn": "inciting", "picture": "Tray", "prose": "Ash fell. Mara sighed. Tomas waited." },
                { "id": "b2", "title": "Done", "turn": "climax", "picture": "Stone", "prose": "Heat faded. Doors opened." }
            ]),
            "s.sentence_length",
        ),
        (
            "bad-rhythm-varied",
            json!({ "sentence-rhythm": "varied" }),
            json!([
                { "id": "b1", "title": "Even one", "turn": "inciting", "picture": "Tray", "prose": "Mara checks the iron tray now. Tomas sweeps the cold grey ash." },
                { "id": "b2", "title": "Even two", "turn": "climax", "picture": "Stone", "prose": "Heat rises from the dark gap. Bread cools along the oak shelf." }
            ]),
            "s.sentence_rhythm",
        ),
        (
            "bad-rhythm-steady",
            json!({ "sentence-rhythm": "steady" }),
            json!([
                { "id": "b1", "title": "Swing", "turn": "inciting", "picture": "Tray", "prose": "Wait. Across the cold north courtyard every baker watched the stone crack cleanly from the iron sill to the brick chimney." },
                { "id": "b2", "title": "More", "turn": "climax", "picture": "Stone", "prose": "Stop. Before noon all three apprentices carried stacked lime trays down the steep alley past the wet fountain." }
            ]),
            "s.sentence_rhythm",
        ),
        (
            "bad-para",
            json!({ "paragraph-length": 2 }),
            json!([
                { "id": "b1", "title": "Packed", "turn": "inciting", "picture": "Tray", "prose": "One sentence. Two sentences. Three sentences." },
                { "id": "b2", "title": "Clean", "turn": "climax", "picture": "Stone", "prose": "One sentence." }
            ]),
            "s.paragraph_length",
        ),
        (
            "bad-contractions-never",
            json!({ "contractions": "never" }),
            json!([
                { "id": "b1", "title": "Don't", "turn": "inciting", "picture": "Tray", "prose": "She doesn't want Tomas to see the crack." },
                { "id": "b2", "title": "Done", "turn": "climax", "picture": "Stone", "prose": "It's too late to hide." }
            ]),
            "s.contractions",
        ),
        (
            "bad-contractions-preferred",
            json!({ "contractions": "preferred" }),
            json!([
                { "id": "b1", "title": "Stiff", "turn": "inciting", "picture": "Tray", "prose": "She does not hide what cannot be repaired." },
                { "id": "b2", "title": "Done", "turn": "climax", "picture": "Stone", "prose": "It is clear to everyone." }
            ]),
            "s.contractions",
        ),
        (
            "bad-prefer-unicode",
            json!({ "prefer-words": ["utilize -> use"] }),
            json!([
                { "id": "b1", "title": "İstanbul GROẞE", "turn": "inciting", "picture": "Tray", "prose": "In İstanbul the GROẞE baker tries to utilize an old chisel." },
                { "id": "b2", "title": "End", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.prefer_words",
        ),
        (
            "bad-aside-en-dash",
            json!({ "aside-marks": ["none"] }),
            json!([
                { "id": "b1", "title": "Dash", "turn": "inciting", "picture": "Tray", "prose": "Mara checked the tray – still warm – and frowned." },
                { "id": "b2", "title": "End", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.aside_marks",
        ),
        (
            "bad-heading-sentence",
            json!({ "heading-case": "sentence" }),
            json!([
                { "id": "b1", "title": "Every Word In Capitalized Title", "turn": "inciting", "picture": "Tray", "prose": "Mara checks the tray." },
                { "id": "b2", "title": "Second Title With The End", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.heading_case",
        ),
        (
            "bad-heading-sentence-allcaps-multi",
            json!({ "heading-case": "sentence" }),
            json!([
                { "id": "b1", "title": "OPEN SHUTTERS", "turn": "inciting", "picture": "Tray", "prose": "Mara checks the tray." },
                { "id": "b2", "title": "Mara waits", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.heading_case",
        ),
        (
            "bad-heading-sentence-allcaps-single",
            json!({ "heading-case": "sentence" }),
            json!([
                { "id": "b1", "title": "COLLAPSE", "turn": "inciting", "picture": "Tray", "prose": "Mara checks the tray." },
                { "id": "b2", "title": "Mara waits", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.heading_case",
        ),
        (
            "bad-heading-ap",
            json!({ "heading-case": "title-ap" }),
            json!([
                { "id": "b1", "title": "Crack In the Hearth Stone", "turn": "inciting", "picture": "Tray", "prose": "Mara checks the tray." },
                { "id": "b2", "title": "walk into fire", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.heading_case",
        ),
        (
            "bad-heading-chicago",
            json!({ "heading-case": "title-chicago" }),
            json!([
                { "id": "b1", "title": "Crack Through The Hearth Stone", "turn": "inciting", "picture": "Tray", "prose": "Mara checks the tray." },
                { "id": "b2", "title": "Stone splits", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.heading_case",
        ),
        (
            "bad-heading-upper",
            json!({ "heading-case": "upper" }),
            json!([
                { "id": "b1", "title": "SCORCHED UNDERSIDES", "turn": "inciting", "picture": "Tray", "prose": "Mara checks the tray." },
                { "id": "b2", "title": "OPEN shutters", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.heading_case",
        ),
        (
            "bad-emphasis-bold",
            json!({ "emphasis": ["none"] }),
            json!([
                { "id": "b1", "title": "Bold", "turn": "inciting", "picture": "Tray", "prose": "Mara sees the **cracked** stone." },
                { "id": "b2", "title": "End", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.emphasis",
        ),
        (
            "bad-emphasis-multi-italics",
            json!({ "emphasis": ["none"] }),
            json!([
                { "id": "b1", "title": "Italics", "turn": "inciting", "picture": "Tray", "prose": "Mara reads the _cold wet ash_ along the sill." },
                { "id": "b2", "title": "End", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.emphasis",
        ),
        (
            "bad-emphasis-italics-punct",
            json!({ "emphasis": ["none"] }),
            json!([
                { "id": "b1", "title": "Stop", "turn": "inciting", "picture": "Tray", "prose": "She hears *Wait!* from the yard." },
                { "id": "b2", "title": "End", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.emphasis",
        ),
        (
            "bad-exclaim",
            json!({ "exclamation-marks": "never" }),
            json!([
                { "id": "b1", "title": "Loud", "turn": "inciting", "picture": "Tray", "prose": "Fire! Sparks fly!" },
                { "id": "b2", "title": "End", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.exclamation_marks",
        ),
        (
            "bad-emoji",
            json!({ "emoji": "never" }),
            json!([
                { "id": "b1", "title": "Spark", "turn": "inciting", "picture": "Tray", "prose": "Sparks rise 🔥 above the brick." },
                { "id": "b2", "title": "End", "turn": "climax", "picture": "Stone", "prose": "She opens the door." }
            ]),
            "s.emoji",
        ),
    ];

    for (label, tone, beats, expected_check) in bad_cases {
        let out = run_written_with_tone(&world, label, tone, beats, false);
        assert_eq!(out.state, OrderState::Abandoned, "{label} should abandon");
        let failed = failed_checks(&world, label);
        assert!(
            failed.iter().any(|c| c == expected_check),
            "{label}: expected failed check {expected_check}, got {failed:?}"
        );
    }

    // 2. Acronyms (`DNS`, `LED`), Markdown bullet lists (`* item`), snake_case (`read_only`),
    //    and emoji inside inline code (`` `🔥` ``) pass cleanly without false positives.
    let compliant_beats = json!([
        {
            "id": "b1",
            "title": "Scorched DNS tray check",
            "turn": "inciting",
            "picture": "Charred loaf bottoms and amber LED on tray.",
            "prose": "Mara scrapes six burnt crusts after checking DNS and amber LED beside `read_only` and `🔥`.\n* One cracked brick sits under the iron damper near the door."
        },
        {
            "id": "b2",
            "title": "Open shutters by noon",
            "turn": "climax",
            "picture": "Hearth stone splits across the centre.",
            "prose": "The hearth cracks cleanly down the middle at noon. Mara unbolts the shutters and calls Tomas to fetch the chisel. Together they clear the brick bed and begin again."
        }
    ]);
    let pass_tone = json!({
        "language-tag": "en-GB",
        "sentence-length": 11,
        "sentence-rhythm": "steady",
        "paragraph-length": 3,
        "contractions": "never",
        "prefer-words": ["utilize -> use"],
        "aside-marks": ["none"],
        "heading-case": "sentence",
        "emphasis": ["none"],
        "exclamation-marks": "never",
        "emoji": "never"
    });
    let pass_out =
        run_written_with_tone(&world, "compliant-tone", pass_tone, compliant_beats, false);
    assert_eq!(
        pass_out.state,
        OrderState::Made,
        "reasons: {:?}",
        pass_out.reasons
    );

    // 3. `emoji = "rare"` with occasional emoji in prose reports `unproven` (never an invented cap).
    let rare_out = run_written_with_tone(
        &world,
        "rare-emoji",
        json!({ "emoji": "rare" }),
        json!([
            { "id": "b1", "title": "First", "turn": "inciting", "picture": "Tray", "prose": "Sparks rise 🔥 once." },
            { "id": "b2", "title": "End", "turn": "climax", "picture": "Stone", "prose": "Doors open." }
        ]),
        false,
    );
    assert_eq!(
        rare_out.state,
        OrderState::Made,
        "unexpected reasons: {:?}",
        rare_out.reasons
    );
    assert!(
        rare_out
            .unproven_checks
            .iter()
            .any(|u| u.check == "s.emoji" || u.check == "cdsq.tone.emoji"),
        "{:?}",
        rare_out.unproven_checks
    );
}

#[test]
fn format_structure_grounding_and_order_language_checks_catch_faults() {
    let world = World::new("checks-structural");

    // 1. `s.grounding` catches mismatch against cdss `grounding = "factual"`.
    let mut entries = Map::new();
    entries.insert(
        "story".to_owned(),
        entry_json(
            "cdss",
            "factual-story",
            json!({ "grounding": "factual" }),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    let door = StaticDoor(bundle_from_entries(entries));
    let mut ord = make_order(
        KIND_STORY,
        json!({
            "title": "Harbour ledger",
            "premise": "Clerk audits oil casks.",
            "written": {
                "title": "Harbour ledger",
                "premise": "Clerk audits oil casks.",
                "grounding": "invented",
                "beats": [
                    { "id": "b1", "title": "One", "turn": "inciting", "picture": "Ledger", "prose": "Mara opens the ledger." },
                    { "id": "b2", "title": "Two", "turn": "climax", "picture": "Seal", "prose": "She stamps the manifest." }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord.work = Some("bad-grounding".to_owned());
    ord.entries
        .insert("story".to_owned(), "factual-story".to_owned());
    let cai = FileCai::new(world.dir.join("cai-structural"), Wait::NowAnyTier);
    let mut env = world.env(&ord, &door);
    env.models = Some(&cai);
    let grounding_out = kit::run(&Story, &ord, &env).unwrap();
    assert_eq!(grounding_out.state, OrderState::Abandoned);
    let grounding_failed = failed_checks(&world, "bad-grounding");
    assert!(
        grounding_failed.iter().any(|c| c == "s.grounding"),
        "{grounding_failed:?}"
    );

    // 1b. A minimal `cdss` entry without `grounding` must NOT enforce neutral "invented" default.
    let mut min_entries = Map::new();
    min_entries.insert(
        "story".to_owned(),
        entry_json(
            "cdss",
            "minimal-story",
            json!({
                "character": ["taut"],
                "signature": "Soot on the sill.",
                "never": ["no speeches"]
            }),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    let min_door = StaticDoor(bundle_from_entries(min_entries));
    let mut ord_min = make_order(
        KIND_STORY,
        json!({
            "title": "Harbour ledger",
            "premise": "Clerk audits oil casks.",
            "written": {
                "title": "Harbour ledger",
                "premise": "Clerk audits oil casks.",
                "grounding": "factual",
                "beats": [
                    { "id": "b1", "title": "One", "turn": "inciting", "picture": "Ledger", "prose": "Mara opens the ledger." },
                    { "id": "b2", "title": "Two", "turn": "climax", "picture": "Seal", "prose": "She stamps the manifest." }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord_min.work = Some("minimal-story-allows-factual".to_owned());
    ord_min
        .entries
        .insert("story".to_owned(), "minimal-story".to_owned());
    let mut env_min = world.env(&ord_min, &min_door);
    env_min.models = Some(&cai);
    let min_out = kit::run(&Story, &ord_min, &env_min).unwrap();
    assert_eq!(min_out.state, OrderState::Made, "{:?}", min_out.reasons);

    // 2. `order.language = Some("en-GB")` catches US spelling even when tone has no language-tag!
    let mut ord_lang = make_order(
        KIND_STORY,
        json!({
            "title": "Harbour color",
            "premise": "Clerk checks paint.",
            "written": {
                "title": "Harbour color",
                "premise": "Clerk checks paint.",
                "beats": [
                    { "id": "b1", "title": "One", "turn": "inciting", "picture": "Tin", "prose": "The gray color faded in the center." },
                    { "id": "b2", "title": "Two", "turn": "climax", "picture": "Brush", "prose": "Wait until the favor dries." }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord_lang.work = Some("bad-order-lang".to_owned());
    ord_lang.language = Some("en-GB".to_owned());
    let empty_door = StaticDoor(bundle_from_entries(Map::new()));
    let mut env_lang = world.env(&ord_lang, &empty_door);
    env_lang.models = Some(&cai);
    let lang_out = kit::run(&Story, &ord_lang, &env_lang).unwrap();
    assert_eq!(lang_out.state, OrderState::Abandoned);
    let lang_failed = failed_checks(&world, "bad-order-lang");
    assert!(
        lang_failed.iter().any(|c| c == "s.language_tag"),
        "{lang_failed:?}"
    );

    // 3. `s.format` and `s.structure` catch malformed Made outputs & mismatched marks via kit::run.
    struct BadMadeGen {
        wrong_role: bool,
    }
    impl Generator for BadMadeGen {
        fn declaration(&self) -> Declaration {
            Story.declaration()
        }
        fn corrects_itself(&self) -> bool {
            false
        }
        fn checks(&self) -> Vec<Box<dyn cgs::kit::Check>> {
            checks::all()
        }
        fn assemble(&self, _make: &Make<'_>) -> cgs::Result<Made> {
            let md_role = if self.wrong_role { "story-md" } else { "story" };
            Ok(Made {
                outputs: vec![
                    MadeOutput {
                        role: "story".to_owned(),
                        bytes: br#"{"title":"T","premise":"P","characters":[],"grounding":"invented","arc":"three-act","opening":"inside-action","chronology":"linear","focalization":"internal-single","narrator":"outside","ending":"resolved","beats":[{"id":"b1","title":"A","turn":"inciting","picture":"P","prose":"Body."},{"id":"b2","title":"B","turn":"climax","picture":"Q","prose":"Body."}]}"#.to_vec(),
                        media_type: "application/json".to_owned(),
                        pixels: None,
                        duration_ms: None,
                    },
                    MadeOutput {
                        role: md_role.to_owned(),
                        bytes: b"# T\n\n## A\n\nBody.\n\n## B\n\nBody.\n".to_vec(),
                        media_type: "text/markdown".to_owned(),
                        pixels: None,
                        duration_ms: None,
                    },
                ],
                alt: Default::default(),
                captions: Vec::new(),
                language: None,
                rights: Rights {
                    holder: "House".to_owned(),
                    license: "CC-BY-4.0".to_owned(),
                    territories: vec!["001".to_owned()],
                    audience: "general".to_owned(),
                    third_party: Vec::new(),
                },
                people: Vec::new(),
                settings: Map::new(),
                prompt: None,
                seed: None,
                by: By::CODE,
                used_fields: Default::default(),
                not_followed: Vec::new(),
                adjustments: Vec::new(),
                check_results: Vec::new(),
                marks: vec![
                    Mark {
                        id: "beat".to_owned(),
                        kind: MarkKind::Place,
                        position: MarkPosition::Number(2),
                        length: Some(2),
                        words: None,
                    },
                    Mark {
                        id: "beat:wrong".to_owned(),
                        kind: MarkKind::Place,
                        position: MarkPosition::Number(1),
                        length: None,
                        words: None,
                    },
                ],
            })
        }
    }

    let mut ord_fmt = make_order(
        KIND_STORY,
        json!({
            "title": "T",
            "premise": "P",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord_fmt.work = Some("bad-fmt".to_owned());
    let mut env_fmt = world.env(&ord_fmt, &empty_door);
    env_fmt.models = Some(&cai);
    let fmt_out = kit::run(&BadMadeGen { wrong_role: true }, &ord_fmt, &env_fmt).unwrap();
    assert_eq!(fmt_out.state, OrderState::Abandoned);
    let fmt_failed = failed_checks(&world, "bad-fmt");
    assert!(fmt_failed.iter().any(|c| c == "s.format"), "{fmt_failed:?}");

    let mut ord_str = make_order(
        KIND_STORY,
        json!({
            "title": "T",
            "premise": "P",
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord_str.work = Some("bad-struct".to_owned());
    let mut env_str = world.env(&ord_str, &empty_door);
    env_str.models = Some(&cai);
    let str_out = kit::run(&BadMadeGen { wrong_role: false }, &ord_str, &env_str).unwrap();
    assert_eq!(str_out.state, OrderState::Abandoned);
    let str_failed = failed_checks(&world, "bad-struct");
    assert!(
        str_failed.iter().any(|c| c == "s.structure"),
        "{str_failed:?}"
    );
}

#[test]
fn cdsq_checks_are_answered_where_code_can_and_unproven_never_marked_passed() {
    // Wire real cds-forms/cdsq if present, else construct a temp cdsq directory matching its schema.
    let world = World::new("checks-cdsq");
    let cdsq_dir = world.dir.join("cdsq/checks");
    std::fs::create_dir_all(&cdsq_dir).unwrap();
    std::fs::write(
        cdsq_dir.join("story.toml"),
        r#"contract = 1
category = "story"

[[check]]
field = "character"
who = "model"
how = "Read and judge character."
ask = "Does it fit?"
kept = "Matches."
reason = "off_style"

[[check]]
field = "signature"
who = "person"
how = "Read blind."
ask = "Recognisable?"
kept = "Lands."
reason = "off_style"
"#,
    )
    .unwrap();
    std::fs::write(
        cdsq_dir.join("tone.toml"),
        r#"contract = 1
category = "tone"

[[check]]
field = "sentence-length"
who = "code"
how = "Mean words per sentence."
measure = "text.sentence_length"
tool = ""
kept = "Within +/-2 words."
reason = "off_style"

[[check]]
field = "sentence-rhythm"
who = "code"
how = "Sample SD of sentence lengths."
measure = "text.sentence_length_sd"
tool = ""
kept = "Matches steady or varied."
reason = "off_style"

[[check]]
field = "warmth"
who = "model"
how = "Judge interpersonal distance."
ask = "Warm enough?"
kept = "Matches warmth."
reason = "off_style"
"#,
    )
    .unwrap();

    let mut entries = Map::new();
    entries.insert(
        "story".to_owned(),
        entry_json(
            "cdss",
            "s1",
            json!({ "character": ["taut"], "signature": "A cracked stone." }),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    entries.insert(
        "tone".to_owned(),
        entry_json(
            "cdst",
            "t1",
            json!({ "sentence-length": 6, "sentence-rhythm": "steady", "warmth": "warm" }),
            json!([]),
            json!([]),
            json!([]),
        ),
    );
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, entries);
    let door = FileDoor::new(&bundle_path);
    let cai = FileCai::new(world.dir.join("cai"), Wait::NowAnyTier);

    // Only 2 sentences total -> sentence-rhythm (< 4 sentences) MUST stay Unproven (never Passed!).
    let mut ord = make_order(
        KIND_STORY,
        json!({
            "title": "Short rough-length text",
            "premise": "Two sentences total.",
            "written": {
                "title": "Short rough-length text",
                "premise": "Two sentences total.",
                "beats": [
                    { "id": "b1", "title": "First beat", "turn": "inciting", "picture": "Tray", "prose": "Mara scrapes six charred loaves today." },
                    { "id": "b2", "title": "Second beat", "turn": "climax", "picture": "Stone", "prose": "Tomas opens the wooden shutters outside." }
                ]
            },
            "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
        }),
    );
    ord.work = Some("cdsq-unproven".to_owned());
    ord.entries.insert("story".to_owned(), "s1".to_owned());
    ord.entries.insert("tone".to_owned(), "t1".to_owned());

    let mut env = world.env(&ord, &door);
    env.models = Some(&cai);
    env.cdsq = Some(world.dir.join("cdsq"));

    let out = kit::run(&Story, &ord, &env).unwrap();
    assert_eq!(out.state, OrderState::Made);

    // model/person checks in cdsq remain in open_checks.
    assert!(
        out.open_checks.contains(&OpenCheck {
            category: "story".to_owned(),
            field: "character".to_owned(),
            who: cgs::reason::Judged::Model,
            how: "Read and judge character.".to_owned(),
        }),
        "{:?}",
        out.open_checks
    );
    assert!(
        out.open_checks
            .iter()
            .any(|c| c.category == "tone" && c.field == "warmth"),
        "{:?}",
        out.open_checks
    );

    // sentence-rhythm (< 4 sentences) is unproven, never passed!
    assert!(
        out.unproven_checks
            .iter()
            .any(|u| u.check == "s.sentence_rhythm" || u.check == "cdsq.tone.sentence-rhythm"),
        "expected sentence-rhythm in unproven_checks: {:?}",
        out.unproven_checks
    );

    // CheckDecl::answers declared for all 11 tone code checks.
    let decl = Story.declaration();
    let total_answers: usize = decl.checks.iter().map(|c| c.answers.len()).sum();
    assert_eq!(total_answers, 11);
}
