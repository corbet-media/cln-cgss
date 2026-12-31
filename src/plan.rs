//! Deterministic story planning from `StoryBrief`, resolved `cdsb`/`cdss`/`cdso`/`cdst`
//! descriptions, and verbatim `person_words`.

use std::collections::BTreeMap;

use cgs::noun::PersonNote;

use crate::brief::StoryBrief;
use crate::style::ResolvedDescription;

/// One planned beat slot before rendering or model generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedBeat {
    pub id: String,
    pub about: String,
    pub turn: String,
    pub who: Vec<String>,
    pub goal: Option<String>,
    pub obstacle: Option<String>,
    pub outcome: Option<String>,
    pub picture: Option<String>,
    pub feel: Option<String>,
    pub viewer_knows: Option<String>,
    pub plotline: Option<String>,
    pub place: Option<String>,
    pub time: Option<String>,
    pub focalizer: Option<String>,
    pub teller: Option<String>,
    pub outline_role: Option<String>,
    pub example_overrides: BTreeMap<String, String>,
}

/// Resolved story blueprint used by `src/prompt.rs`, `src/render.rs`, and `src/checks.rs`.
#[derive(Clone, Debug, PartialEq)]
pub struct StoryPlan {
    pub rough: bool,
    pub language: Option<String>,
    pub person_words: Vec<String>,
    pub brand_display_name: Option<String>,
    pub outline_aim: Option<String>,
    pub outline_progression: Option<String>,
    pub outline_flow: Option<String>,
    pub grounding: String,
    pub grounding_rule: String,
    pub arc: String,
    pub opening: String,
    pub chronology: String,
    pub focalization: String,
    pub default_focalizer: Option<String>,
    pub narrator: String,
    pub default_teller: Option<String>,
    pub ending: String,
    pub beats: Vec<PlannedBeat>,
}

fn grounding_instruction(grounding: &str) -> String {
    match grounding {
        "factual" => {
            "Factual retelling only: stick strictly to verified events, people, and outcomes from brief.facts; invent no scenes, quotes, or motives."
        }
        "dramatized" => {
            "Dramatized from real events: keep real outcomes and people truthful, reconstructing scenes or dialogue strictly within brief.facts and never boundaries."
        }
        "composite" => {
            "Composite grounded in real cases: combine or anonymize names/details while preserving real mechanisms and never inventing impossible claims."
        }
        "invented" => {
            "Invented/parable/fictional narrative: coherent concrete world and causality serving the premise."
        }
        other => return format!("Truth grounding: {other}."),
    }
    .to_owned()
}

fn default_turns_for_arc(arc: &str, rough: bool, target_beats: Option<u32>) -> Vec<&'static str> {
    if rough {
        return match target_beats {
            Some(1) => vec!["inciting"],
            _ => vec!["inciting", "climax"],
        };
    }
    let base: Vec<&'static str> = match arc {
        "heros-journey" => vec![
            "setup",
            "inciting",
            "escalation",
            "setback",
            "climax",
            "resolution",
        ],
        "freytag-pyramid" => vec!["setup", "inciting", "climax", "setback", "resolution"],
        "kishotenketsu" => vec!["setup", "development", "shift", "resolution"],
        "problem-transformation" => vec!["inciting", "escalation", "turning-point", "resolution"],
        "episodic" => vec!["vignette", "vignette", "return"],
        "accumulation" => vec!["setup", "development", "escalation", "climax"],
        _ => vec!["inciting", "turning-point", "climax", "resolution"],
    };
    match target_beats {
        Some(n) if (n as usize) < base.len() => {
            let n = n as usize;
            if n == 1 {
                vec![base[0]]
            } else {
                let mut out = base[..n - 1].to_vec();
                out.push(*base.last().unwrap_or(&"resolution"));
                out
            }
        }
        Some(n) if (n as usize) > base.len() => {
            let mut out = base;
            while out.len() < n as usize {
                let insert_at = out.len().saturating_sub(1);
                out.insert(insert_at, "escalation");
            }
            out
        }
        _ => base,
    }
}

pub fn build_plan(
    brief: &StoryBrief,
    desc: &ResolvedDescription,
    person_words: &[PersonNote],
    rough: bool,
    order_language: Option<&str>,
) -> StoryPlan {
    let story = &desc.story;
    let outline = &desc.outline;
    let tone = &desc.tone;
    let grounding = story
        .grounding
        .clone()
        .unwrap_or_else(|| "invented".to_owned());
    let arc = story.arc.clone().unwrap_or_else(|| "three-act".to_owned());
    let opening = story
        .opening
        .clone()
        .unwrap_or_else(|| "inside-action".to_owned());
    let chronology = story
        .chronology
        .clone()
        .unwrap_or_else(|| "linear".to_owned());
    let focalization = story
        .focalization
        .clone()
        .unwrap_or_else(|| "internal-single".to_owned());
    let narrator = story
        .narrator
        .clone()
        .unwrap_or_else(|| "outside".to_owned());
    let ending = story
        .ending
        .clone()
        .unwrap_or_else(|| "resolved".to_owned());
    let language = order_language.map(str::to_owned).or_else(|| {
        tone.language_tag
            .as_ref()
            .and_then(|s| s.as_value())
            .cloned()
    });

    let person_texts: Vec<String> = person_words
        .iter()
        .map(|p| p.text.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect();

    let beats = if !story.parts.is_empty() {
        story
            .parts
            .iter()
            .enumerate()
            .map(|(idx, p)| {
                let turn = p.turn.clone().unwrap_or_else(|| {
                    if idx == 0 { "inciting" } else { "development" }.to_owned()
                });
                let outline_role = outline.parts.get(idx).and_then(|op| op.role.clone());
                PlannedBeat {
                    id: p.id.clone(),
                    about: p.about.clone(),
                    turn,
                    who: p.who.clone(),
                    goal: p.goal.clone(),
                    obstacle: p.obstacle.clone(),
                    outcome: p.outcome.clone(),
                    picture: p.picture.clone(),
                    feel: p.feel.clone(),
                    viewer_knows: p.viewer_knows.clone(),
                    plotline: p.plotline.clone(),
                    place: p.place.clone().or_else(|| story.setting.clone()),
                    time: p.time.clone(),
                    focalizer: p.part_focalizer.clone().or_else(|| story.focalizer.clone()),
                    teller: p.part_teller.clone().or_else(|| story.teller.clone()),
                    outline_role,
                    example_overrides: p.example_overrides.clone(),
                }
            })
            .collect()
    } else if !outline.parts.is_empty() && !rough {
        let turns_len = outline.parts.len();
        outline
            .parts
            .iter()
            .enumerate()
            .map(|(idx, op)| {
                let role = op.role.clone();
                let turn = role.clone().unwrap_or_else(|| {
                    if idx == 0 {
                        "inciting"
                    } else if idx + 1 == turns_len {
                        "resolution"
                    } else {
                        "development"
                    }
                    .to_owned()
                });
                PlannedBeat {
                    id: op.id.clone(),
                    about: op.about.clone(),
                    turn,
                    who: Vec::new(),
                    goal: None,
                    obstacle: None,
                    outcome: None,
                    picture: None,
                    feel: None,
                    viewer_knows: None,
                    plotline: None,
                    place: story.setting.clone(),
                    time: None,
                    focalizer: story.focalizer.clone(),
                    teller: story.teller.clone(),
                    outline_role: role,
                    example_overrides: BTreeMap::new(),
                }
            })
            .collect()
    } else {
        let turns = default_turns_for_arc(&arc, rough, brief.target_beats);
        let turns_len = turns.len();
        turns
            .into_iter()
            .enumerate()
            .map(|(idx, turn)| {
                let about = if idx == 0 {
                    format!("Enter via {opening} ({chronology})")
                } else if idx + 1 == turns_len || matches!(turn, "resolution") {
                    format!("Close tension with ending = {ending}")
                } else {
                    format!("Advance {turn} turn")
                };
                PlannedBeat {
                    id: format!("beat-{}", idx + 1),
                    about,
                    turn: turn.to_owned(),
                    who: Vec::new(),
                    goal: None,
                    obstacle: None,
                    outcome: None,
                    picture: None,
                    feel: None,
                    viewer_knows: None,
                    plotline: None,
                    place: story.setting.clone(),
                    time: None,
                    focalizer: story.focalizer.clone(),
                    teller: story.teller.clone(),
                    outline_role: outline.parts.get(idx).and_then(|op| op.role.clone()),
                    example_overrides: BTreeMap::new(),
                }
            })
            .collect()
    };

    StoryPlan {
        rough,
        language,
        person_words: person_texts,
        brand_display_name: desc.brand.display_name.clone(),
        outline_aim: outline.aim.clone(),
        outline_progression: outline.progression.clone(),
        outline_flow: outline.flow.clone(),
        grounding_rule: grounding_instruction(&grounding),
        grounding,
        arc,
        opening,
        chronology,
        focalization,
        default_focalizer: story.focalizer.clone(),
        narrator,
        default_teller: story.teller.clone(),
        ending,
        beats,
    }
}
