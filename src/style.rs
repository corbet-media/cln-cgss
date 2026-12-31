//! Maps resolved `cdsb` (`brand`), `cdss` (`story`), `cdso` (`outline`), and `cdst` (`tone` via
//! `cgs-tone`) descriptions into typed generator parameters, tracking `used_fields` and reporting
//! invalid/unsupported values in `not_followed`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use cgs::Result;
use cgs::descriptions::{EntryExample, EntryView, MadeNotFollowed, Uses};
use cgs::door::ResolvedField;
use cgs_tone::{ExampleWordsRef, FieldInput, Tone, ToneSetting, WrittenFor};
use serde_json::{Value, json};

pub const NEUTRAL_STORY_NAME: &str = "cgss-neutral-arc";
pub const NEUTRAL_TONE_NAME: &str = "cgss-neutral-tone";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExampleHint {
    pub id: String,
    pub shows: Vec<String>,
    pub like: bool,
    pub note: String,
    pub snippets: Vec<String>,
}

/// One `[[part]]` beat specification from `cdss`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryPartSpec {
    pub id: String,
    pub about: String,
    pub turn: Option<String>,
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
    pub part_focalizer: Option<String>,
    pub part_teller: Option<String>,
    pub example_overrides: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedStoryStyle {
    pub has_entry: bool,
    pub description_name: String,
    pub used_fields: Vec<String>,
    pub not_followed: Vec<MadeNotFollowed>,
    pub character: Vec<String>,
    pub signature: Option<String>,
    pub never: Vec<String>,
    pub characters: Vec<String>,
    pub conflict: Option<String>,
    pub stakes: Option<String>,
    pub change: Option<String>,
    pub grounding: Option<String>,
    pub setting: Option<String>,
    pub audience: Option<String>,
    pub theme: Option<String>,
    pub genre: Vec<String>,
    pub motifs: Vec<String>,
    pub arc: Option<String>,
    pub opening: Option<String>,
    pub chronology: Option<String>,
    pub focalization: Option<String>,
    pub focalizer: Option<String>,
    pub narrator: Option<String>,
    pub teller: Option<String>,
    pub ending: Option<String>,
    pub parts: Vec<StoryPartSpec>,
    pub words: Vec<String>,
    pub examples: Vec<ExampleHint>,
    pub example_overrides: BTreeMap<String, String>,
}

impl ResolvedStoryStyle {
    pub fn neutral() -> Self {
        Self {
            has_entry: false,
            description_name: NEUTRAL_STORY_NAME.to_owned(),
            used_fields: Vec::new(),
            not_followed: Vec::new(),
            character: Vec::new(),
            signature: None,
            never: Vec::new(),
            characters: Vec::new(),
            conflict: None,
            stakes: None,
            change: None,
            grounding: None,
            setting: None,
            audience: None,
            theme: None,
            genre: Vec::new(),
            motifs: Vec::new(),
            arc: None,
            opening: None,
            chronology: None,
            focalization: None,
            focalizer: None,
            narrator: None,
            teller: None,
            ending: None,
            parts: Vec::new(),
            words: Vec::new(),
            examples: Vec::new(),
            example_overrides: BTreeMap::new(),
        }
    }
}

/// Optional brand voice/identity hints resolved from `cdsb`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedBrandStyle {
    pub has_entry: bool,
    pub description_name: Option<String>,
    pub used_fields: Vec<String>,
    pub not_followed: Vec<MadeNotFollowed>,
    pub character: Vec<String>,
    pub signature: Option<String>,
    pub never: Vec<String>,
    pub display_name: Option<String>,
    pub slogan: Option<String>,
    pub short_name: Option<String>,
    pub words: Vec<String>,
    pub examples: Vec<ExampleHint>,
    pub example_overrides: BTreeMap<String, String>,
}

/// One `[[part]]` slot from `cdso`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlinePartSpec {
    pub id: String,
    pub about: String,
    pub role: Option<String>,
    pub example_overrides: BTreeMap<String, String>,
}

/// Optional structural outline hints resolved from `cdso`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedOutlineStyle {
    pub has_entry: bool,
    pub description_name: Option<String>,
    pub used_fields: Vec<String>,
    pub not_followed: Vec<MadeNotFollowed>,
    pub character: Vec<String>,
    pub signature: Option<String>,
    pub never: Vec<String>,
    pub aim: Option<String>,
    pub progression: Option<String>,
    pub flow: Option<String>,
    pub parts: Vec<OutlinePartSpec>,
    pub words: Vec<String>,
    pub examples: Vec<ExampleHint>,
    pub example_overrides: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedDescription {
    pub brand: ResolvedBrandStyle,
    pub story: ResolvedStoryStyle,
    pub outline: ResolvedOutlineStyle,
    pub tone: Tone,
    pub tone_description_name: String,
    pub tone_words: Vec<String>,
    pub tone_examples: Vec<ExampleHint>,
    pub used_fields: BTreeMap<String, Vec<String>>,
    pub not_followed: Vec<MadeNotFollowed>,
}

fn followed_tone_fields() -> &'static BTreeSet<String> {
    static FIELDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    FIELDS.get_or_init(|| {
        let uses = Uses::from_toml(crate::generator::USES_TOML).expect("valid uses.toml");
        uses.category
            .get("tone")
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    })
}

impl ResolvedDescription {
    /// Resolves `brand`, `story`, `outline`, and `tone` entries (`order_language` overrides
    /// `tone.language-tag` when different).
    pub fn from_entries(
        entries: &BTreeMap<String, EntryView>,
        order_language: Option<&str>,
    ) -> Result<Self> {
        let brand = resolve_brand(entries.get("brand"));
        let story = resolve_story(entries.get("story"));
        let outline = resolve_outline(entries.get("outline"));
        let tone_res = resolve_tone(entries.get("tone"), order_language);

        let mut used_fields = BTreeMap::new();
        if !brand.used_fields.is_empty() {
            used_fields.insert("brand".to_owned(), brand.used_fields.clone());
        }
        if !story.used_fields.is_empty() {
            used_fields.insert("story".to_owned(), story.used_fields.clone());
        }
        if !outline.used_fields.is_empty() {
            used_fields.insert("outline".to_owned(), outline.used_fields.clone());
        }
        if !tone_res.used_fields.is_empty() {
            used_fields.insert("tone".to_owned(), tone_res.used_fields);
        }

        let mut not_followed = brand.not_followed.clone();
        not_followed.extend(story.not_followed.clone());
        not_followed.extend(outline.not_followed.clone());
        not_followed.extend(tone_res.not_followed);

        Ok(Self {
            brand,
            story,
            outline,
            tone: tone_res.tone,
            tone_description_name: tone_res.description_name,
            tone_words: tone_res.words,
            tone_examples: tone_res.examples,
            used_fields,
            not_followed,
        })
    }

    /// Removes a field blocked by `ModelProfile::cannot` from `used_fields`, `example_overrides`,
    /// and the resolved category data.
    pub fn clear_followed_field(&mut self, category: &str, field: &str) {
        if let Some(fields) = self.used_fields.get_mut(category) {
            fields.retain(|f| f != field);
            if fields.is_empty() {
                self.used_fields.remove(category);
            }
        }
        match category {
            "brand" => {
                self.brand.example_overrides.remove(field);
                match field {
                    "character" => self.brand.character.clear(),
                    "signature" => self.brand.signature = None,
                    "never" => self.brand.never.clear(),
                    "display-name" => self.brand.display_name = None,
                    "slogan" => self.brand.slogan = None,
                    "short-name" => self.brand.short_name = None,
                    _ => {}
                }
            }
            "story" => {
                self.story.example_overrides.remove(field);
                match field {
                    "character" => self.story.character.clear(),
                    "signature" => self.story.signature = None,
                    "never" => self.story.never.clear(),
                    "characters" => self.story.characters.clear(),
                    "conflict" => self.story.conflict = None,
                    "stakes" => self.story.stakes = None,
                    "change" => self.story.change = None,
                    "grounding" => self.story.grounding = None,
                    "setting" => self.story.setting = None,
                    "audience" => self.story.audience = None,
                    "theme" => self.story.theme = None,
                    "genre" => self.story.genre.clear(),
                    "motifs" => self.story.motifs.clear(),
                    "arc" => self.story.arc = None,
                    "opening" => self.story.opening = None,
                    "chronology" => self.story.chronology = None,
                    "focalization" => self.story.focalization = None,
                    "focalizer" => self.story.focalizer = None,
                    "narrator" => self.story.narrator = None,
                    "teller" => self.story.teller = None,
                    "ending" => self.story.ending = None,
                    "turn" | "who" | "goal" | "obstacle" | "outcome" | "picture" | "feel"
                    | "viewer-knows" | "plotline" | "place" | "time" | "part-focalizer"
                    | "part-teller" => {
                        for p in &mut self.story.parts {
                            p.example_overrides.remove(field);
                            match field {
                                "turn" => p.turn = None,
                                "who" => p.who.clear(),
                                "goal" => p.goal = None,
                                "obstacle" => p.obstacle = None,
                                "outcome" => p.outcome = None,
                                "picture" => p.picture = None,
                                "feel" => p.feel = None,
                                "viewer-knows" => p.viewer_knows = None,
                                "plotline" => p.plotline = None,
                                "place" => p.place = None,
                                "time" => p.time = None,
                                "part-focalizer" => p.part_focalizer = None,
                                "part-teller" => p.part_teller = None,
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            "outline" => {
                self.outline.example_overrides.remove(field);
                match field {
                    "character" => self.outline.character.clear(),
                    "signature" => self.outline.signature = None,
                    "never" => self.outline.never.clear(),
                    "aim" => self.outline.aim = None,
                    "progression" => self.outline.progression = None,
                    "flow" => self.outline.flow = None,
                    "role" => {
                        for p in &mut self.outline.parts {
                            p.role = None;
                            p.example_overrides.remove("role");
                        }
                    }
                    _ => {}
                }
            }
            "tone" => match field {
                "character" => self.tone.character = None,
                "signature" => self.tone.signature = None,
                "never" => self.tone.never = None,
                "formality" => self.tone.formality = None,
                "warmth" => self.tone.warmth = None,
                "enthusiasm" => self.tone.enthusiasm = None,
                "respect" => self.tone.respect = None,
                "directness" => self.tone.directness = None,
                "certainty" => self.tone.certainty = None,
                "speaker" => self.tone.speaker = None,
                "reader" => self.tone.reader = None,
                "address-form" => self.tone.address_form = None,
                "language-tag" => self.tone.language_tag = None,
                "written-for" => self.tone.written_for = None,
                "sentence-structure" => self.tone.sentence_structure = None,
                "sentence-rhythm" => self.tone.sentence_rhythm = None,
                "sentence-length" => self.tone.sentence_length = None,
                "paragraph-length" => self.tone.paragraph_length = None,
                "grammatical-voice" => self.tone.grammatical_voice = None,
                "tense" => self.tone.tense = None,
                "vocabulary" => self.tone.vocabulary = None,
                "concreteness" => self.tone.concreteness = None,
                "figurative-language" => self.tone.figurative_language = None,
                "contractions" => self.tone.contractions = None,
                "prefer-words" => self.tone.prefer_words = None,
                "aside-marks" => self.tone.aside_marks = None,
                "heading-case" => self.tone.heading_case = None,
                "list-use" => self.tone.list_use = None,
                "emphasis" => self.tone.emphasis = None,
                "exclamation-marks" => self.tone.exclamation_marks = None,
                "emoji" => self.tone.emoji = None,
                _ => {}
            },
            _ => {}
        }
    }
}

fn push_unique(vec: &mut Vec<String>, id: &str) {
    if !vec.iter().any(|existing| existing == id) {
        vec.push(id.to_owned());
    }
}

fn reject_field(
    out: &mut Vec<MadeNotFollowed>,
    category: &str,
    field: &str,
    val: &Value,
    reason: &str,
) {
    if !out
        .iter()
        .any(|nf| nf.category == category && nf.field == field)
    {
        out.push(MadeNotFollowed {
            category: category.to_owned(),
            field: field.to_owned(),
            value: val.clone(),
            reason: reason.to_owned(),
        });
    }
}

fn parse_string_field(field: &ResolvedField) -> std::result::Result<Option<String>, String> {
    match field.value.as_ref().filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(s.trim().to_owned())),
        Some(_) => Err("expected a non-empty string".to_owned()),
    }
}

fn parse_list_field(field: &ResolvedField) -> std::result::Result<Option<Vec<String>>, String> {
    match field.value.as_ref().filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(Value::Array(arr)) => {
            let mut items = Vec::with_capacity(arr.len());
            for v in arr {
                let Some(s) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                    return Err("expected a list of non-empty strings".to_owned());
                };
                items.push(s.to_owned());
            }
            if items.is_empty() {
                return Err("expected a non-empty list".to_owned());
            }
            Ok(Some(items))
        }
        Some(_) => Err("expected a list of strings".to_owned()),
    }
}

fn record_example_override(
    field: &ResolvedField,
    overrides: &mut BTreeMap<String, String>,
) -> bool {
    let Some(ex) = &field.example else {
        return false;
    };
    overrides.insert(
        field.id.clone(),
        format!("example {:?} ({}): {}", ex.id, ex.level, ex.note),
    );
    true
}

fn collect_words(entry: &EntryView) -> Vec<String> {
    entry
        .words
        .iter()
        .map(|w| w.text.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect()
}

fn collect_examples(raw: &[EntryExample]) -> Vec<ExampleHint> {
    raw.iter()
        .filter_map(|ex| {
            let mut snippets = Vec::new();
            for f in &ex.files {
                if f.descriptor.media_type.starts_with("text/")
                    && let Ok(bytes) = f.read()
                    && let Ok(txt) = String::from_utf8(bytes)
                {
                    let trimmed = txt.trim();
                    if !trimmed.is_empty() {
                        snippets.push(trimmed.to_owned());
                    }
                }
            }
            // Without a note or a snippet only the id would be printed, which the model cannot
            // look up.
            (!ex.note.trim().is_empty() || !snippets.is_empty()).then(|| ExampleHint {
                id: ex.id.clone(),
                shows: ex.shows.clone(),
                like: ex.like,
                note: ex.note.clone(),
                snippets,
            })
        })
        .collect()
}

fn is_field_set(f: &ResolvedField) -> bool {
    f.value.as_ref().is_some_and(|v| !v.is_null()) || f.example.is_some()
}

fn is_followed_brand(id: &str) -> bool {
    matches!(
        id,
        "character" | "signature" | "never" | "display-name" | "slogan" | "short-name"
    )
}

fn is_followed_story_field(id: &str) -> bool {
    matches!(
        id,
        "character"
            | "signature"
            | "never"
            | "characters"
            | "conflict"
            | "stakes"
            | "change"
            | "grounding"
            | "setting"
            | "audience"
            | "theme"
            | "genre"
            | "motifs"
            | "arc"
            | "opening"
            | "chronology"
            | "focalization"
            | "focalizer"
            | "narrator"
            | "teller"
            | "ending"
    )
}

fn is_followed_story_part_field(id: &str) -> bool {
    matches!(
        id,
        "turn"
            | "who"
            | "goal"
            | "obstacle"
            | "outcome"
            | "picture"
            | "feel"
            | "viewer-knows"
            | "plotline"
            | "place"
            | "time"
            | "part-focalizer"
            | "part-teller"
    )
}

fn is_followed_outline_field(id: &str) -> bool {
    matches!(
        id,
        "character" | "signature" | "never" | "aim" | "progression" | "flow"
    )
}

fn resolve_brand(entry: Option<&EntryView>) -> ResolvedBrandStyle {
    let mut b = ResolvedBrandStyle::default();
    let Some(entry) = entry else {
        return b;
    };
    b.has_entry = true;
    b.description_name = Some(format!("brand:{}", entry.resolved));
    b.words = collect_words(entry);
    b.examples = collect_examples(&entry.examples);

    let mut used = Vec::new();
    let mut nf = Vec::new();
    for field in &entry.fields {
        if !is_field_set(field) || !is_followed_brand(field.id.as_str()) {
            continue;
        }
        // Example over field (`cds/docs/LAYOUT.md`).
        if record_example_override(field, &mut b.example_overrides) {
            push_unique(&mut used, &field.id);
            continue;
        }
        let Some(raw_val) = field.value.as_ref().filter(|v| !v.is_null()) else {
            continue;
        };
        match field.id.as_str() {
            "character" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    b.character = v;
                    push_unique(&mut used, "character");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "brand", "character", raw_val, &why),
            },
            "signature" => match parse_string_field(field) {
                Ok(v) => {
                    b.signature = v;
                    push_unique(&mut used, "signature");
                }
                Err(why) => reject_field(&mut nf, "brand", "signature", raw_val, &why),
            },
            "never" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    b.never = v;
                    push_unique(&mut used, "never");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "brand", "never", raw_val, &why),
            },
            "display-name" => match parse_string_field(field) {
                Ok(v) => {
                    b.display_name = v;
                    push_unique(&mut used, "display-name");
                }
                Err(why) => reject_field(&mut nf, "brand", "display-name", raw_val, &why),
            },
            "slogan" => match parse_string_field(field) {
                Ok(v) => {
                    b.slogan = v;
                    push_unique(&mut used, "slogan");
                }
                Err(why) => reject_field(&mut nf, "brand", "slogan", raw_val, &why),
            },
            "short-name" => match parse_string_field(field) {
                Ok(v) => {
                    b.short_name = v;
                    push_unique(&mut used, "short-name");
                }
                Err(why) => reject_field(&mut nf, "brand", "short-name", raw_val, &why),
            },
            _ => {}
        }
    }
    used.retain(|u| !nf.iter().any(|n| n.field == *u));
    b.used_fields = used;
    b.not_followed = nf;
    b
}

fn resolve_outline(entry: Option<&EntryView>) -> ResolvedOutlineStyle {
    let mut o = ResolvedOutlineStyle::default();
    let Some(entry) = entry else {
        return o;
    };
    o.has_entry = true;
    o.description_name = Some(format!("outline:{}", entry.resolved));
    o.words = collect_words(entry);
    o.examples = collect_examples(&entry.examples);

    let mut used = Vec::new();
    let mut nf = Vec::new();
    for field in &entry.fields {
        if !is_field_set(field) || !is_followed_outline_field(field.id.as_str()) {
            continue;
        }
        if record_example_override(field, &mut o.example_overrides) {
            push_unique(&mut used, &field.id);
            continue;
        }
        let Some(raw_val) = field.value.as_ref().filter(|v| !v.is_null()) else {
            continue;
        };
        match field.id.as_str() {
            "character" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    o.character = v;
                    push_unique(&mut used, "character");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "outline", "character", raw_val, &why),
            },
            "signature" => match parse_string_field(field) {
                Ok(v) => {
                    o.signature = v;
                    push_unique(&mut used, "signature");
                }
                Err(why) => reject_field(&mut nf, "outline", "signature", raw_val, &why),
            },
            "never" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    o.never = v;
                    push_unique(&mut used, "never");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "outline", "never", raw_val, &why),
            },
            "aim" => match parse_string_field(field) {
                Ok(v) => {
                    o.aim = v;
                    push_unique(&mut used, "aim");
                }
                Err(why) => reject_field(&mut nf, "outline", "aim", raw_val, &why),
            },
            "progression" => match parse_string_field(field) {
                Ok(v) => {
                    o.progression = v;
                    push_unique(&mut used, "progression");
                }
                Err(why) => reject_field(&mut nf, "outline", "progression", raw_val, &why),
            },
            "flow" => match parse_string_field(field) {
                Ok(v) => {
                    o.flow = v;
                    push_unique(&mut used, "flow");
                }
                Err(why) => reject_field(&mut nf, "outline", "flow", raw_val, &why),
            },
            _ => {}
        }
    }

    for part in &entry.parts {
        let mut spec = OutlinePartSpec {
            id: part.id.clone(),
            about: part.about.clone(),
            role: None,
            example_overrides: BTreeMap::new(),
        };
        for field in &part.fields {
            if !is_field_set(field) || field.id != "role" {
                continue;
            }
            if record_example_override(field, &mut spec.example_overrides) {
                push_unique(&mut used, "role");
                continue;
            }
            let Some(raw_val) = field.value.as_ref().filter(|v| !v.is_null()) else {
                continue;
            };
            match parse_string_field(field) {
                Ok(v) => {
                    spec.role = v;
                    push_unique(&mut used, "role");
                }
                Err(why) => reject_field(&mut nf, "outline", "role", raw_val, &why),
            }
        }
        o.parts.push(spec);
    }

    used.retain(|u| !nf.iter().any(|n| n.field == *u));
    o.example_overrides
        .retain(|k, _| !nf.iter().any(|n| n.field == *k));
    for p in &mut o.parts {
        p.example_overrides
            .retain(|k, _| !nf.iter().any(|n| n.field == *k));
    }
    o.used_fields = used;
    o.not_followed = nf;
    o
}

fn resolve_story(entry: Option<&EntryView>) -> ResolvedStoryStyle {
    let mut s = ResolvedStoryStyle::neutral();
    let Some(entry) = entry else {
        return s;
    };
    s.has_entry = true;
    s.description_name = format!("story:{}", entry.resolved);
    s.words = collect_words(entry);
    s.examples = collect_examples(&entry.examples);

    let mut used = Vec::new();
    let mut nf = Vec::new();

    for field in &entry.fields {
        if !is_field_set(field) || !is_followed_story_field(field.id.as_str()) {
            continue;
        }
        if record_example_override(field, &mut s.example_overrides) {
            push_unique(&mut used, &field.id);
            continue;
        }
        let Some(raw_val) = field.value.as_ref().filter(|v| !v.is_null()) else {
            continue;
        };
        match field.id.as_str() {
            "character" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    s.character = v;
                    push_unique(&mut used, "character");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "character", raw_val, &why),
            },
            "never" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    s.never = v;
                    push_unique(&mut used, "never");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "never", raw_val, &why),
            },
            "characters" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    s.characters = v;
                    push_unique(&mut used, "characters");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "characters", raw_val, &why),
            },
            "genre" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    s.genre = v;
                    push_unique(&mut used, "genre");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "genre", raw_val, &why),
            },
            "motifs" => match parse_list_field(field) {
                Ok(Some(v)) => {
                    s.motifs = v;
                    push_unique(&mut used, "motifs");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "motifs", raw_val, &why),
            },
            "signature" => match parse_string_field(field) {
                Ok(v) => {
                    s.signature = v;
                    push_unique(&mut used, "signature");
                }
                Err(why) => reject_field(&mut nf, "story", "signature", raw_val, &why),
            },
            "conflict" => match parse_string_field(field) {
                Ok(v) => {
                    s.conflict = v;
                    push_unique(&mut used, "conflict");
                }
                Err(why) => reject_field(&mut nf, "story", "conflict", raw_val, &why),
            },
            "stakes" => match parse_string_field(field) {
                Ok(v) => {
                    s.stakes = v;
                    push_unique(&mut used, "stakes");
                }
                Err(why) => reject_field(&mut nf, "story", "stakes", raw_val, &why),
            },
            "change" => match parse_string_field(field) {
                Ok(v) => {
                    s.change = v;
                    push_unique(&mut used, "change");
                }
                Err(why) => reject_field(&mut nf, "story", "change", raw_val, &why),
            },
            "grounding" => match parse_string_field(field) {
                Ok(Some(v)) => {
                    s.grounding = Some(v);
                    push_unique(&mut used, "grounding");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "grounding", raw_val, &why),
            },
            "setting" => match parse_string_field(field) {
                Ok(v) => {
                    s.setting = v;
                    push_unique(&mut used, "setting");
                }
                Err(why) => reject_field(&mut nf, "story", "setting", raw_val, &why),
            },
            "audience" => match parse_string_field(field) {
                Ok(v) => {
                    s.audience = v;
                    push_unique(&mut used, "audience");
                }
                Err(why) => reject_field(&mut nf, "story", "audience", raw_val, &why),
            },
            "theme" => match parse_string_field(field) {
                Ok(v) => {
                    s.theme = v;
                    push_unique(&mut used, "theme");
                }
                Err(why) => reject_field(&mut nf, "story", "theme", raw_val, &why),
            },
            "arc" => match parse_string_field(field) {
                Ok(Some(v)) => {
                    s.arc = Some(v);
                    push_unique(&mut used, "arc");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "arc", raw_val, &why),
            },
            "opening" => match parse_string_field(field) {
                Ok(Some(v)) => {
                    s.opening = Some(v);
                    push_unique(&mut used, "opening");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "opening", raw_val, &why),
            },
            "chronology" => match parse_string_field(field) {
                Ok(Some(v)) => {
                    s.chronology = Some(v);
                    push_unique(&mut used, "chronology");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "chronology", raw_val, &why),
            },
            "focalization" => match parse_string_field(field) {
                Ok(Some(v)) => {
                    s.focalization = Some(v);
                    push_unique(&mut used, "focalization");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "focalization", raw_val, &why),
            },
            "focalizer" => match parse_string_field(field) {
                Ok(v) => {
                    s.focalizer = v;
                    push_unique(&mut used, "focalizer");
                }
                Err(why) => reject_field(&mut nf, "story", "focalizer", raw_val, &why),
            },
            "narrator" => match parse_string_field(field) {
                Ok(Some(v)) => {
                    s.narrator = Some(v);
                    push_unique(&mut used, "narrator");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "narrator", raw_val, &why),
            },
            "teller" => match parse_string_field(field) {
                Ok(v) => {
                    s.teller = v;
                    push_unique(&mut used, "teller");
                }
                Err(why) => reject_field(&mut nf, "story", "teller", raw_val, &why),
            },
            "ending" => match parse_string_field(field) {
                Ok(Some(v)) => {
                    s.ending = Some(v);
                    push_unique(&mut used, "ending");
                }
                Ok(None) => {}
                Err(why) => reject_field(&mut nf, "story", "ending", raw_val, &why),
            },
            _ => {}
        }
    }

    for part in &entry.parts {
        let mut spec = StoryPartSpec {
            id: part.id.clone(),
            about: part.about.clone(),
            turn: None,
            who: Vec::new(),
            goal: None,
            obstacle: None,
            outcome: None,
            picture: None,
            feel: None,
            viewer_knows: None,
            plotline: None,
            place: None,
            time: None,
            part_focalizer: None,
            part_teller: None,
            example_overrides: BTreeMap::new(),
        };
        for field in &part.fields {
            if !is_field_set(field) || !is_followed_story_part_field(field.id.as_str()) {
                continue;
            }
            if record_example_override(field, &mut spec.example_overrides) {
                push_unique(&mut used, &field.id);
                continue;
            }
            let Some(raw_val) = field.value.as_ref().filter(|v| !v.is_null()) else {
                continue;
            };
            match field.id.as_str() {
                "turn" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.turn = v;
                        push_unique(&mut used, "turn");
                    }
                    Err(why) => reject_field(&mut nf, "story", "turn", raw_val, &why),
                },
                "who" => match parse_list_field(field) {
                    Ok(Some(v)) => {
                        spec.who = v;
                        push_unique(&mut used, "who");
                    }
                    Ok(None) => {}
                    Err(why) => reject_field(&mut nf, "story", "who", raw_val, &why),
                },
                "goal" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.goal = v;
                        push_unique(&mut used, "goal");
                    }
                    Err(why) => reject_field(&mut nf, "story", "goal", raw_val, &why),
                },
                "obstacle" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.obstacle = v;
                        push_unique(&mut used, "obstacle");
                    }
                    Err(why) => reject_field(&mut nf, "story", "obstacle", raw_val, &why),
                },
                "outcome" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.outcome = v;
                        push_unique(&mut used, "outcome");
                    }
                    Err(why) => reject_field(&mut nf, "story", "outcome", raw_val, &why),
                },
                "picture" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.picture = v;
                        push_unique(&mut used, "picture");
                    }
                    Err(why) => reject_field(&mut nf, "story", "picture", raw_val, &why),
                },
                "feel" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.feel = v;
                        push_unique(&mut used, "feel");
                    }
                    Err(why) => reject_field(&mut nf, "story", "feel", raw_val, &why),
                },
                "viewer-knows" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.viewer_knows = v;
                        push_unique(&mut used, "viewer-knows");
                    }
                    Err(why) => reject_field(&mut nf, "story", "viewer-knows", raw_val, &why),
                },
                "plotline" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.plotline = v;
                        push_unique(&mut used, "plotline");
                    }
                    Err(why) => reject_field(&mut nf, "story", "plotline", raw_val, &why),
                },
                "place" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.place = v;
                        push_unique(&mut used, "place");
                    }
                    Err(why) => reject_field(&mut nf, "story", "place", raw_val, &why),
                },
                "time" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.time = v;
                        push_unique(&mut used, "time");
                    }
                    Err(why) => reject_field(&mut nf, "story", "time", raw_val, &why),
                },
                "part-focalizer" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.part_focalizer = v;
                        push_unique(&mut used, "part-focalizer");
                    }
                    Err(why) => reject_field(&mut nf, "story", "part-focalizer", raw_val, &why),
                },
                "part-teller" => match parse_string_field(field) {
                    Ok(v) => {
                        spec.part_teller = v;
                        push_unique(&mut used, "part-teller");
                    }
                    Err(why) => reject_field(&mut nf, "story", "part-teller", raw_val, &why),
                },
                _ => {}
            }
        }
        s.parts.push(spec);
    }

    used.retain(|u| !nf.iter().any(|n| n.field == *u));
    s.example_overrides
        .retain(|k, _| !nf.iter().any(|n| n.field == *k));
    for p in &mut s.parts {
        p.example_overrides
            .retain(|k, _| !nf.iter().any(|n| n.field == *k));
    }
    s.used_fields = used;
    s.not_followed = nf;
    s
}

struct ToneResolution {
    tone: Tone,
    description_name: String,
    words: Vec<String>,
    examples: Vec<ExampleHint>,
    used_fields: Vec<String>,
    not_followed: Vec<MadeNotFollowed>,
}

fn resolve_tone(entry: Option<&EntryView>, order_language: Option<&str>) -> ToneResolution {
    let Some(entry) = entry else {
        return ToneResolution {
            tone: Tone::default(),
            description_name: NEUTRAL_TONE_NAME.to_owned(),
            words: Vec::new(),
            examples: Vec::new(),
            used_fields: Vec::new(),
            not_followed: Vec::new(),
        };
    };

    let tone_uses = followed_tone_fields();
    let inputs = entry
        .fields
        .iter()
        .filter(|f| tone_uses.contains(&f.id))
        .map(|f| FieldInput {
            id: &f.id,
            value: f.value.as_ref(),
            example: f.example.as_ref().map(|ex| ExampleWordsRef {
                id: &ex.id,
                level: &ex.level,
                note: &ex.note,
            }),
        });
    let mut read = Tone::read(inputs);
    let mut not_followed: Vec<MadeNotFollowed> = read
        .not_followed
        .into_iter()
        .map(|nf| MadeNotFollowed {
            category: "tone".to_owned(),
            field: nf.field,
            value: nf.value,
            reason: nf.reason,
        })
        .collect();

    if let Some(ToneSetting::Value(wf)) = &read.tone.written_for
        && matches!(wf, WrittenFor::Sung | WrittenFor::Ui)
    {
        let label = wf.label().to_owned();
        read.tone.written_for = None;
        read.used_fields.retain(|f| f != "written-for");
        reject_field(
            &mut not_followed,
            "tone",
            "written-for",
            &json!(label),
            "story.arc makes narrative prose or spoken story arcs, not sung lyrics or UI copy",
        );
    }

    if let Some(ord) = order_language
        && let Some(ToneSetting::Value(tag)) = &read.tone.language_tag
        && !ord.eq_ignore_ascii_case(tag)
    {
        let tag_val = tag.clone();
        read.tone.language_tag = None;
        read.used_fields.retain(|f| f != "language-tag");
        reject_field(
            &mut not_followed,
            "tone",
            "language-tag",
            &json!(tag_val),
            &format!("overridden by order.language ({ord})"),
        );
    }

    ToneResolution {
        tone: read.tone,
        description_name: format!("tone:{}", entry.resolved),
        words: collect_words(entry),
        examples: collect_examples(&entry.examples),
        used_fields: read.used_fields,
        not_followed,
    }
}
