//! Parses model-returned or caller-written stories into canonical JSON, Markdown, and marks.

use std::collections::BTreeSet;

use cgs::noun::{Mark, MarkKind, MarkPosition, is_plain_name};
use cgs::{Refusal, Result};

use crate::brief::{StoryDocument, WrittenStory};
use crate::plan::StoryPlan;
use crate::style::ResolvedDescription;

pub struct RenderedStory {
    pub json_bytes: Vec<u8>,
    pub markdown: String,
    pub marks: Vec<Mark>,
}

fn check_opt_blank(opt: &Option<String>, path: &str, out: &mut Vec<String>) {
    if opt.as_deref().is_some_and(|s| s.trim().is_empty()) {
        out.push(format!("optional field {path} must not be blank"));
    }
}

fn check_items_blank(items: &[String], path: &str, out: &mut Vec<String>) {
    if items.iter().any(|s| s.trim().is_empty()) {
        out.push(format!("string entry in {path} must not be blank"));
    }
}

fn clean_opt(opt: Option<String>) -> Option<String> {
    opt.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn clean_vec(items: Vec<String>) -> Vec<String> {
    items
        .into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Collects semantic faults inside a syntactically valid `WrittenStory` so `s.structure` reports
/// them with `Cause::Model` without dropping paid outputs.
pub fn validate_written_semantics(written: &WrittenStory) -> Vec<String> {
    let mut faults = Vec::new();
    if written.title.trim().is_empty() {
        faults.push("story title is blank".to_owned());
    }
    if written.premise.trim().is_empty() {
        faults.push("story premise is blank".to_owned());
    }
    if written.beats.is_empty() {
        faults.push("story contains zero beats".to_owned());
    }
    check_items_blank(&written.characters, "characters", &mut faults);
    check_items_blank(&written.motifs, "motifs", &mut faults);
    for (opt, name) in [
        (&written.conflict, "conflict"),
        (&written.stakes, "stakes"),
        (&written.change, "change"),
        (&written.grounding, "grounding"),
        (&written.setting, "setting"),
        (&written.theme, "theme"),
        (&written.arc, "arc"),
        (&written.opening, "opening"),
        (&written.chronology, "chronology"),
        (&written.focalization, "focalization"),
        (&written.focalizer, "focalizer"),
        (&written.narrator, "narrator"),
        (&written.teller, "teller"),
        (&written.ending, "ending"),
    ] {
        check_opt_blank(opt, name, &mut faults);
    }

    let mut seen_ids = BTreeSet::new();
    for (idx, beat) in written.beats.iter().enumerate() {
        if !is_plain_name(&beat.id) || beat.id == "beat" {
            faults.push(format!("beat[{idx}] id {:?} is invalid", beat.id));
        } else if !seen_ids.insert(beat.id.as_str()) {
            faults.push(format!("duplicate beat id {:?}", beat.id));
        }
        if beat.title.trim().is_empty() {
            faults.push(format!("beat {} has blank title", beat.id));
        }
        if beat.turn.trim().is_empty() {
            faults.push(format!("beat {} has blank turn", beat.id));
        }
        if beat.picture.trim().is_empty() {
            faults.push(format!("beat {} has blank picture", beat.id));
        }
        if beat.prose.trim().is_empty() {
            faults.push(format!("beat {} has blank prose", beat.id));
        }
        check_items_blank(&beat.who, &format!("beats[{idx}].who"), &mut faults);
        check_items_blank(
            &beat.motifs_used,
            &format!("beats[{idx}].motifsUsed"),
            &mut faults,
        );
        for (opt, name) in [
            (&beat.goal, "goal"),
            (&beat.obstacle, "obstacle"),
            (&beat.outcome, "outcome"),
            (&beat.feel, "feel"),
            (&beat.viewer_knows, "viewerKnows"),
            (&beat.plotline, "plotline"),
            (&beat.place, "place"),
            (&beat.time, "time"),
            (&beat.focalizer, "focalizer"),
            (&beat.teller, "teller"),
        ] {
            check_opt_blank(opt, &format!("beats[{idx}].{name}"), &mut faults);
        }
    }
    faults
}

/// Parses and semantically validates a model response (used directly by unit tests).
pub fn parse_model_story(
    bytes: &[u8],
    plan: &StoryPlan,
    desc: &ResolvedDescription,
) -> Result<StoryDocument> {
    let parsed = cgs::answer::read::<WrittenStory>(bytes)
        .map_err(|e| Refusal::unavailable(e.to_string()))?;
    let sem = validate_written_semantics(&parsed);
    if !sem.is_empty() {
        return Err(Refusal::unavailable(sem.join("; ")));
    }
    Ok(resolve_document(parsed, plan, desc))
}

/// Fills omitted spine fields from the resolved `StoryPlan` and `cdss` description.
pub fn resolve_document(
    written: WrittenStory,
    plan: &StoryPlan,
    desc: &ResolvedDescription,
) -> StoryDocument {
    let s = &desc.story;
    let chars = clean_vec(written.characters);
    let motifs = clean_vec(written.motifs);
    let beats = written
        .beats
        .into_iter()
        .map(|mut b| {
            b.title = b.title.trim().to_owned();
            b.turn = b.turn.trim().to_owned();
            b.picture = b.picture.trim().to_owned();
            b.prose = b.prose.trim().to_owned();
            b.who = clean_vec(b.who);
            b.motifs_used = clean_vec(b.motifs_used);
            b.goal = clean_opt(b.goal);
            b.obstacle = clean_opt(b.obstacle);
            b.outcome = clean_opt(b.outcome);
            b.feel = clean_opt(b.feel);
            b.viewer_knows = clean_opt(b.viewer_knows);
            b.plotline = clean_opt(b.plotline);
            b.place = clean_opt(b.place);
            b.time = clean_opt(b.time);
            b.focalizer = clean_opt(b.focalizer);
            b.teller = clean_opt(b.teller);
            b
        })
        .collect();

    StoryDocument {
        title: written.title.trim().to_owned(),
        premise: written.premise.trim().to_owned(),
        characters: if chars.is_empty() {
            s.characters.clone()
        } else {
            chars
        },
        conflict: clean_opt(written.conflict).or_else(|| s.conflict.clone()),
        stakes: clean_opt(written.stakes).or_else(|| s.stakes.clone()),
        change: clean_opt(written.change).or_else(|| s.change.clone()),
        grounding: clean_opt(written.grounding).unwrap_or_else(|| plan.grounding.clone()),
        setting: clean_opt(written.setting).or_else(|| s.setting.clone()),
        theme: clean_opt(written.theme).or_else(|| s.theme.clone()),
        motifs: if motifs.is_empty() {
            s.motifs.clone()
        } else {
            motifs
        },
        arc: clean_opt(written.arc).unwrap_or_else(|| plan.arc.clone()),
        opening: clean_opt(written.opening).unwrap_or_else(|| plan.opening.clone()),
        chronology: clean_opt(written.chronology).unwrap_or_else(|| plan.chronology.clone()),
        focalization: clean_opt(written.focalization).unwrap_or_else(|| plan.focalization.clone()),
        focalizer: clean_opt(written.focalizer).or_else(|| plan.default_focalizer.clone()),
        narrator: clean_opt(written.narrator).unwrap_or_else(|| plan.narrator.clone()),
        teller: clean_opt(written.teller).or_else(|| plan.default_teller.clone()),
        ending: clean_opt(written.ending).unwrap_or_else(|| plan.ending.clone()),
        beats,
    }
}

/// Renders canonical `story.json`, verbatim `story.md` (without mutating titles),
/// and `"beat"` + `"beat:<id>"` `Place` marks.
pub fn render_story(doc: &StoryDocument) -> Result<RenderedStory> {
    let mut json_bytes = serde_json::to_vec_pretty(doc)
        .map_err(|e| Refusal::unavailable(format!("cannot encode story.json: {e}")))?;
    json_bytes.push(b'\n');

    let mut md = String::new();
    md.push_str("# ");
    md.push_str(doc.title.trim());
    md.push('\n');

    for beat in &doc.beats {
        md.push('\n');
        md.push_str("## ");
        md.push_str(beat.title.trim());
        md.push_str("\n\n");
        md.push_str(beat.prose.trim());
        md.push('\n');
    }

    let mut marks = Vec::with_capacity(1 + doc.beats.len());
    marks.push(Mark {
        id: "beat".to_owned(),
        kind: MarkKind::Place,
        position: MarkPosition::Number(doc.beats.len() as i64),
        length: Some(doc.beats.len() as u64),
        words: Some(doc.premise.clone()),
    });
    for (idx, beat) in doc.beats.iter().enumerate() {
        marks.push(Mark {
            id: format!("beat:{}", beat.id),
            kind: MarkKind::Place,
            position: MarkPosition::Number((idx + 1) as i64),
            length: None,
            words: Some(format!("[{}] {}", beat.turn, beat.picture)),
        });
    }

    Ok(RenderedStory {
        json_bytes,
        markdown: md,
        marks,
    })
}
