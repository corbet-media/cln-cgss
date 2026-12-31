//! Output-measured quality checks for `cgss`, delegating `cdsq/checks/tone.toml` measures to
//! `cgs-tone`.

use std::collections::BTreeSet;

use cgs::kit::{Check, Fault, Finding, Made, MadeOutput, Make};
use cgs::noun::{By, CdsqAnswer, is_plain_name};
use cgs::reason::{Cause, ReasonCode};
use cgs_tone::{CheckOptions, CheckOutcome};

use crate::brief::{StoryBrief, StoryDocument, WrittenStory};
use crate::render::validate_written_semantics;
use crate::style::ResolvedDescription;

pub const CHECKS: [(&str, ReasonCode); 14] = [
    ("s.format", ReasonCode::Format),
    ("s.structure", ReasonCode::Defect),
    ("s.grounding", ReasonCode::OffBrief),
    ("s.language_tag", ReasonCode::Language),
    ("s.sentence_length", ReasonCode::OffStyle),
    ("s.sentence_rhythm", ReasonCode::OffStyle),
    ("s.paragraph_length", ReasonCode::OffStyle),
    ("s.contractions", ReasonCode::OffStyle),
    ("s.prefer_words", ReasonCode::OffStyle),
    ("s.aside_marks", ReasonCode::OffStyle),
    ("s.heading_case", ReasonCode::Type),
    ("s.emphasis", ReasonCode::OffStyle),
    ("s.exclamation_marks", ReasonCode::OffStyle),
    ("s.emoji", ReasonCode::OffStyle),
];

fn tone_cdsq_id(id: &str) -> Option<&'static str> {
    match id {
        "s.language_tag" => Some("cdsq.tone.language-tag"),
        "s.sentence_length" => Some("cdsq.tone.sentence-length"),
        "s.sentence_rhythm" => Some("cdsq.tone.sentence-rhythm"),
        "s.paragraph_length" => Some("cdsq.tone.paragraph-length"),
        "s.contractions" => Some("cdsq.tone.contractions"),
        "s.prefer_words" => Some("cdsq.tone.prefer-words"),
        "s.aside_marks" => Some("cdsq.tone.aside-marks"),
        "s.heading_case" => Some("cdsq.tone.heading-case"),
        "s.emphasis" => Some("cdsq.tone.emphasis"),
        "s.exclamation_marks" => Some("cdsq.tone.exclamation-marks"),
        "s.emoji" => Some("cdsq.tone.emoji"),
        _ => None,
    }
}

/// `cdsq` code checks directly answered by each declared `cgss` check.
pub fn cdsq_answers(id: &str) -> Vec<CdsqAnswer> {
    if let Some(cdsq_id) = tone_cdsq_id(id)
        && let Some(info) = cgs_tone::CODE_CHECKS.iter().find(|c| c.id == cdsq_id)
    {
        return vec![CdsqAnswer {
            category: "tone".to_owned(),
            field: info.field.to_owned(),
            measure: Some(info.measure.to_owned()),
        }];
    }
    Vec::new()
}

struct SCheck(&'static str, ReasonCode, fn(&Made, &Make<'_>) -> Finding);

impl Check for SCheck {
    fn id(&self) -> &str {
        self.0
    }
    fn code(&self) -> ReasonCode {
        self.1
    }
    fn commit(&self) -> Option<String> {
        option_env!("CGS_BUILD_COMMIT").map(str::to_owned)
    }
    fn run(&self, made: &Made, make: &Make<'_>) -> Finding {
        (self.2)(made, make)
    }
}

pub fn all() -> Vec<Box<dyn Check>> {
    CHECKS
        .iter()
        .map(|&(id, code)| -> Box<dyn Check> {
            let runner: fn(&Made, &Make<'_>) -> Finding = match id {
                "s.format" => check_format,
                "s.structure" => check_structure,
                "s.grounding" => check_grounding,
                other => {
                    let _ = other;
                    // Tone checks dispatch by check id via `ToneCheck`.
                    return Box::new(ToneCheck(id, code));
                }
            };
            Box::new(SCheck(id, code, runner))
        })
        .collect()
}

struct ToneCheck(&'static str, ReasonCode);

impl Check for ToneCheck {
    fn id(&self) -> &str {
        self.0
    }
    fn code(&self) -> ReasonCode {
        self.1
    }
    fn commit(&self) -> Option<String> {
        option_env!("CGS_BUILD_COMMIT").map(str::to_owned)
    }
    fn run(&self, made: &Made, make: &Make<'_>) -> Finding {
        let Some(cdsq_id) = tone_cdsq_id(self.0) else {
            return Finding::fail(format!("unknown tone check {:?}", self.0));
        };
        eval_tone_check(cdsq_id, made, make)
    }
}

fn faults_to_finding(faults: Vec<Fault>) -> Finding {
    if faults.is_empty() {
        Finding::Pass
    } else {
        Finding::Faults(faults)
    }
}

fn is_field_not_followed(made: &Made, category: &str, field: &str) -> bool {
    made.not_followed
        .iter()
        .any(|nf| nf.category == category && nf.field == field)
}

fn is_model_made(made: &Made) -> bool {
    made.by != By::CODE && made.by != By::CALLER
}

fn find_output<'a>(
    outputs: &'a [MadeOutput],
    role: &str,
    media_type: &str,
) -> Option<&'a MadeOutput> {
    outputs
        .iter()
        .find(|o| o.role == role && o.media_type == media_type)
}

fn decode_story(outputs: &[MadeOutput]) -> Result<(StoryDocument, String), Vec<Fault>> {
    let mut faults = Vec::new();
    let json_out = find_output(outputs, "story", "application/json");
    let md_out = find_output(outputs, "story", "text/markdown");

    let doc = match json_out {
        None => {
            faults.push(Fault::new(
                "missing story JSON output (role \"story\", application/json)",
                "emit application/json output with role \"story\"",
            ));
            None
        }
        Some(o) => match serde_json::from_slice::<StoryDocument>(&o.bytes) {
            Ok(doc) => Some(doc),
            Err(e) => {
                faults.push(Fault::new(
                    format!("story.json does not parse: {e}"),
                    "emit valid StoryDocument JSON",
                ));
                None
            }
        },
    };

    let md = match md_out {
        None => {
            faults.push(Fault::new(
                "missing story Markdown output (role \"story\", text/markdown)",
                "emit text/markdown output with role \"story\"",
            ));
            None
        }
        Some(o) => match std::str::from_utf8(&o.bytes) {
            Ok(s) if !s.trim().is_empty() => Some(s.to_owned()),
            Ok(_) => {
                faults.push(Fault::new(
                    "story.md is blank",
                    "render title and beat headings with prose",
                ));
                None
            }
            Err(e) => {
                faults.push(Fault::new(
                    format!("story.md is not valid UTF-8: {e}"),
                    "emit UTF-8 Markdown",
                ));
                None
            }
        },
    };

    if !faults.is_empty() {
        return Err(faults);
    }
    Ok((doc.unwrap(), md.unwrap()))
}

fn resolve_desc(make: &Make<'_>) -> ResolvedDescription {
    ResolvedDescription::from_entries(make.entries, make.order.language.as_deref())
        .expect("ResolvedDescription::from_entries cannot fail")
}

fn proper_noun_tokens(doc: &StoryDocument, desc: &ResolvedDescription) -> Vec<String> {
    let mut set = BTreeSet::new();
    let collect = |src: &str, out: &mut BTreeSet<String>| {
        for tok in src.split(|c: char| !c.is_alphanumeric()) {
            if tok.chars().next().is_some_and(char::is_uppercase) {
                out.insert(tok.to_owned());
            }
        }
    };
    for c in &doc.characters {
        collect(c, &mut set);
    }
    if let Some(f) = &doc.focalizer {
        collect(f, &mut set);
    }
    if let Some(t) = &doc.teller {
        collect(t, &mut set);
    }
    if let Some(s) = &doc.setting {
        collect(s, &mut set);
    }
    for b in &doc.beats {
        for w in &b.who {
            collect(w, &mut set);
        }
        if let Some(p) = &b.place {
            collect(p, &mut set);
        }
    }
    if let Some(d) = &desc.brand.display_name {
        collect(d, &mut set);
    }
    if let Some(s) = &desc.brand.short_name {
        collect(s, &mut set);
    }
    set.into_iter().collect()
}

fn eval_tone_check(cdsq_id: &str, made: &Made, make: &Make<'_>) -> Finding {
    let desc = resolve_desc(make);
    if let Some(field) = cdsq_id.strip_prefix("cdsq.tone.")
        && is_field_not_followed(made, "tone", field)
        && !(field == "language-tag" && make.order.language.is_some())
    {
        return Finding::unproven(format!("tone.{field} was not followed"));
    }
    let Ok((doc, md)) = decode_story(&made.outputs) else {
        return Finding::unproven("cannot evaluate tone check because story output failed format");
    };
    let proper_owned = proper_noun_tokens(&doc, &desc);
    let proper_refs: Vec<&str> = proper_owned.iter().map(String::as_str).collect();
    let opts = CheckOptions {
        language_override: make.order.language.as_deref(),
        bare_title: false,
        is_sung: false,
        known_proper_nouns: &proper_refs,
    };
    match cgs_tone::check(cdsq_id, &desc.tone, &md, &opts) {
        CheckOutcome::Pass => Finding::Pass,
        CheckOutcome::Fail(faults) => Finding::Faults(
            faults
                .into_iter()
                .map(|f| Fault::new(f.note, f.fix).with_place(f.place))
                .collect(),
        ),
        CheckOutcome::Unproven { reason } => Finding::unproven(reason),
    }
}

fn check_format(made: &Made, _make: &Make<'_>) -> Finding {
    let pairs: Vec<(&str, &str)> = made
        .outputs
        .iter()
        .map(|o| (o.role.as_str(), o.media_type.as_str()))
        .collect();
    if is_model_made(made) && pairs == [("story", "application/json")] {
        let Some(json_out) = find_output(&made.outputs, "story", "application/json") else {
            return Finding::fail("missing story JSON output");
        };
        return match cgs::answer::read::<WrittenStory>(&json_out.bytes) {
            Ok(_) => Finding::Pass,
            Err(fault) => fault.reason(),
        };
    }

    let mut faults = Vec::new();
    if pairs != [("story", "application/json"), ("story", "text/markdown")] {
        faults.push(Fault::new(
            format!(
                "outputs {pairs:?} do not match [(\"story\", \"application/json\"), (\"story\", \"text/markdown\")]"
            ),
            "emit \"story\" (application/json) and \"story\" (text/markdown)",
        ));
    }
    if let Err(mut fs) = decode_story(&made.outputs) {
        faults.append(&mut fs);
    }
    faults_to_finding(faults)
}

fn check_structure(made: &Made, make: &Make<'_>) -> Finding {
    if is_model_made(made)
        && find_output(&made.outputs, "story", "text/markdown").is_none()
        && let Some(json_out) = find_output(&made.outputs, "story", "application/json")
    {
        return match cgs::answer::read::<WrittenStory>(&json_out.bytes) {
            Err(_) => {
                Finding::unproven("cannot evaluate structure because story JSON failed format")
            }
            Ok(written) => {
                let faults: Vec<Fault> = validate_written_semantics(&written)
                    .into_iter()
                    .map(|msg| {
                        Fault::new(
                            msg,
                            "ensure title, premise, beat ids/fields, and optional strings are valid and non-blank",
                        )
                        .with_cause(Cause::Model)
                    })
                    .collect();
                if faults.is_empty() {
                    Finding::fail("story missing rendered Markdown output")
                } else {
                    Finding::Faults(faults)
                }
            }
        };
    }

    let (doc, md) = match decode_story(&made.outputs) {
        Ok(pair) => pair,
        Err(fs) => return faults_to_finding(fs),
    };
    let brief = StoryBrief::from_map(&make.order.brief).ok();
    let mut faults = Vec::new();
    if doc.title.trim().is_empty() {
        faults.push(Fault::new("story title is blank", "set a non-blank title"));
    }
    if doc.premise.trim().is_empty() {
        faults.push(Fault::new(
            "story premise is blank",
            "set a one-sentence premise",
        ));
    }
    let min_beats = if make.order.rough || brief.as_ref().and_then(|b| b.target_beats) == Some(1) {
        1
    } else {
        2
    };
    if doc.beats.len() < min_beats {
        faults.push(Fault::new(
            format!(
                "story has {} beat(s), expected at least {min_beats}",
                doc.beats.len()
            ),
            "include at least two causal beats in a finished story",
        ));
    }

    let mut seen_ids = BTreeSet::new();
    for (idx, beat) in doc.beats.iter().enumerate() {
        if !is_plain_name(&beat.id) || beat.id == "beat" {
            faults.push(Fault::new(
                format!("beat[{idx}] id {:?} is invalid", beat.id),
                "use lowercase letters, digits, and hyphens (never \"beat\")",
            ));
        } else if !seen_ids.insert(beat.id.as_str()) {
            faults.push(Fault::new(
                format!("duplicate beat id {:?}", beat.id),
                "give each beat a unique id",
            ));
        }
        if beat.title.trim().is_empty() {
            faults.push(
                Fault::new(format!("beat {} has blank title", beat.id), "name the beat")
                    .with_place(&beat.id),
            );
        }
        if beat.picture.trim().is_empty() {
            faults.push(
                Fault::new(
                    format!("beat {} has blank picture", beat.id),
                    "give a concrete observable action or object in picture",
                )
                .with_place(&beat.id),
            );
        }
        if beat.prose.trim().is_empty() {
            faults.push(
                Fault::new(
                    format!("beat {} has blank prose", beat.id),
                    "write narrative prose for the beat",
                )
                .with_place(&beat.id),
            );
        }
        if !md
            .to_lowercase()
            .contains(&beat.title.trim().to_lowercase())
        {
            faults.push(
                Fault::new(
                    format!("beat {} heading missing from story.md", beat.id),
                    "render every beat heading verbatim into story.md",
                )
                .with_place(&beat.id),
            );
        }
    }

    if !doc.motifs.is_empty() && !make.order.rough {
        let lower_md = md.to_lowercase();
        let any_motif_in_beats = doc.motifs.iter().any(|motif| {
            let m = motif.trim().to_lowercase();
            doc.beats.iter().any(|b| {
                b.motifs_used.iter().any(|u| u.to_lowercase().contains(&m))
                    || b.picture.to_lowercase().contains(&m)
                    || b.prose.to_lowercase().contains(&m)
            }) || lower_md.contains(&m)
        });
        if !any_motif_in_beats {
            faults.push(Fault::new(
                format!("declared motifs {:?} never appear in beats", doc.motifs),
                "weave declared motifs into beats and track in motifsUsed",
            ));
        }
    }

    let expected_marks: Vec<String> = std::iter::once("beat".to_owned())
        .chain(doc.beats.iter().map(|b| format!("beat:{}", b.id)))
        .collect();
    let got_marks: Vec<&str> = made.marks.iter().map(|m| m.id.as_str()).collect();
    if got_marks
        != expected_marks
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    {
        faults.push(Fault::new(
            format!("marks {got_marks:?} do not match expected {expected_marks:?}"),
            "emit \"beat\" summary mark plus one \"beat:<id>\" Place mark per beat in order",
        ));
    }

    faults_to_finding(faults)
}

fn check_grounding(made: &Made, make: &Make<'_>) -> Finding {
    if is_field_not_followed(made, "story", "grounding") {
        return Finding::unproven("story.grounding was not followed");
    }
    let desc = resolve_desc(make);
    if let Some(ex) = desc.story.example_overrides.get("grounding") {
        return Finding::unproven(format!(
            "story.grounding is overridden by {ex}; requires model/person review"
        ));
    }
    let Some(expected) = desc.story.grounding.as_deref() else {
        return Finding::Pass;
    };
    let Ok((doc, _)) = decode_story(&made.outputs) else {
        return Finding::unproven(
            "cannot evaluate grounding check because story output failed format",
        );
    };
    let mut faults = Vec::new();
    if doc.grounding.trim().to_lowercase() != expected.trim().to_lowercase() {
        faults.push(Fault::new(
            format!(
                "story grounding {:?} does not match cdss grounding {:?}",
                doc.grounding, expected
            ),
            format!("set story grounding to {:?}", expected),
        ));
    }
    faults_to_finding(faults)
}
