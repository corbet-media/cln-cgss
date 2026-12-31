//! Single prompt compiler joining brief, resolved `cdsb`/`cdss`/`cdso`/`cdst` descriptions,
//! plan, verbatim person words, inputs and, on a second try, `Make::again`. The root prompting profile decides
//! framing and order; the text of its rules speaks to whoever writes a prompt and is never printed.

use std::fmt::Write as _;

use cgs::models::{CommonRules, ModelInput, ModelProfile};
use cgs::noun::PersonNote;

use crate::brief::{StoryBrief, WrittenStory};
use crate::plan::StoryPlan;
use crate::style::{ExampleHint, ResolvedDescription};

/// Prompting rules supplied by the root (`cai prompt rules`).
#[derive(Clone, Copy, Debug)]
pub enum PromptProfile<'a> {
    Sheet(&'a ModelProfile),
    Common(&'a CommonRules),
}

fn push_opt_line(out: &mut Vec<String>, label: &str, value: Option<&str>) {
    if let Some(v) = value.map(str::trim).filter(|s| !s.is_empty()) {
        out.push(format!("- {label}: {v}"));
    }
}

fn push_list_line(out: &mut Vec<String>, label: &str, items: &[String]) {
    if !items.is_empty() {
        out.push(format!("- {label}: {}", items.join(", ")));
    }
}

fn push_examples(
    out: &mut Vec<String>,
    examples: &[ExampleHint],
    overrides: &std::collections::BTreeMap<String, String>,
) {
    for (field, note) in overrides {
        out.push(format!("- Field example override ({field}): {note}"));
    }
    for ex in examples {
        let dir = if ex.like { "like" } else { "avoid" };
        let shows = if ex.shows.is_empty() {
            "whole".to_owned()
        } else {
            ex.shows.join(", ")
        };
        out.push(format!(
            "- Example {} ({dir}, shows: {shows}): {}",
            ex.id, ex.note
        ));
        for snip in &ex.snippets {
            out.push(format!("  Snippet: {snip}"));
        }
    }
}

fn profile_flags(profile: Option<PromptProfile<'_>>) -> (bool, bool) {
    let rules = match profile {
        Some(PromptProfile::Sheet(p)) => p.rules.as_slice(),
        Some(PromptProfile::Common(c)) => c.rules.as_slice(),
        None => &[],
    };
    let prefer_xml = rules.iter().any(|r| {
        let low = r.id.to_ascii_lowercase();
        let text_low = r.text.to_ascii_lowercase();
        low.contains("xml") || text_low.contains("xml tag")
    });
    let context_first = rules.iter().any(|r| {
        let low = r.id.to_ascii_lowercase();
        let text_low = r.text.to_ascii_lowercase();
        low.contains("context-first") || text_low.contains("context before")
    });
    (prefer_xml, context_first)
}

fn wrap_section(title: &str, tag: &str, body: &str, use_xml: bool) -> String {
    if use_xml {
        format!("<{tag}>\n{body}\n</{tag}>")
    } else {
        format!("## {title}\n{body}")
    }
}

/// Joins brief, resolved `cdsb` + `cdss` + `cdso` + `cdst` descriptions, `StoryPlan`, verbatim
/// `person_words`, attached `inputs` and, on a second try, `Make::again` into one deterministic prompt,
/// framed and ordered as the optional `PromptProfile` asks.
#[allow(clippy::too_many_arguments)]
pub fn compile(
    brief: &StoryBrief,
    plan: &StoryPlan,
    desc: &ResolvedDescription,
    person_words: &[PersonNote],
    order_words: Option<&str>,
    inputs: &[ModelInput],
    again: Option<&str>,
    profile: Option<PromptProfile<'_>>,
) -> String {
    let (use_xml, context_first) = profile_flags(profile);
    let mut sections: Vec<String> = Vec::new();

    // 1. Verbatim person words first (explicitly overriding derived fields if they conflict).
    let mut word_lines: Vec<String> = person_words
        .iter()
        .map(|n| n.text.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    if let Some(w) = order_words.map(str::trim).filter(|s| !s.is_empty())
        && !word_lines.iter().any(|existing| existing == w)
    {
        word_lines.push(w.to_owned());
    }
    let person_sec = if !word_lines.is_empty() {
        let mut lines = vec![
            "Where a derived field and the person's verbatim words disagree, the person's words win:"
                .to_owned(),
        ];
        for line in word_lines {
            lines.push(format!("- {line}"));
        }
        Some(wrap_section(
            "Person's verbatim words",
            "person_words",
            &lines.join("\n"),
            use_xml,
        ))
    } else {
        None
    };

    // 2. Order brief.
    let mut brief_lines = vec![
        format!("- Title: {}", brief.title.trim()),
        format!("- Premise: {}", brief.premise.trim()),
    ];
    push_opt_line(&mut brief_lines, "Audience", brief.audience.as_deref());
    if let Some(n) = brief.target_beats {
        brief_lines.push(format!("- Target beats: {n}"));
    }
    push_list_line(&mut brief_lines, "Verified facts", &brief.facts);
    push_list_line(&mut brief_lines, "Order constraints", &brief.constraints);
    if plan.rough {
        brief_lines.push(
            "- Mode: rough whole placeholder (keep causal spine and concrete marks with concise beats)"
                .to_owned(),
        );
    }
    let brief_sec = wrap_section("Order brief", "brief", &brief_lines.join("\n"), use_xml);

    // 3. Brand verbal identity (cdsb), if supplied.
    let b = &desc.brand;
    let brand_sec = if b.has_entry {
        let mut lines = Vec::new();
        if let Some(name) = &b.description_name {
            lines.push(format!("- Description: {name}"));
        }
        push_list_line(&mut lines, "Character", &b.character);
        push_opt_line(&mut lines, "Signature", b.signature.as_deref());
        push_list_line(&mut lines, "Never", &b.never);
        push_opt_line(&mut lines, "Display name", b.display_name.as_deref());
        push_opt_line(&mut lines, "Short name", b.short_name.as_deref());
        push_opt_line(&mut lines, "Slogan", b.slogan.as_deref());
        for w in &b.words {
            lines.push(format!("- Brand notes: {w}"));
        }
        push_examples(&mut lines, &b.examples, &b.example_overrides);
        Some(wrap_section(
            "Brand voice (cdsb)",
            "brand",
            &lines.join("\n"),
            use_xml,
        ))
    } else {
        None
    };

    // 4. Story description (cdss) + beat plan.
    let s = &desc.story;
    let mut story_lines = vec![format!("- Description: {}", s.description_name)];
    push_list_line(&mut story_lines, "Character", &s.character);
    push_opt_line(&mut story_lines, "Signature", s.signature.as_deref());
    push_list_line(&mut story_lines, "Never", &s.never);
    push_list_line(&mut story_lines, "Characters", &s.characters);
    push_opt_line(&mut story_lines, "Conflict", s.conflict.as_deref());
    push_opt_line(&mut story_lines, "Stakes", s.stakes.as_deref());
    push_opt_line(&mut story_lines, "Change", s.change.as_deref());
    if let Some(grounding) = &s.grounding {
        story_lines.push(format!(
            "- Grounding: {grounding} ({})",
            plan.grounding_rule
        ));
    }
    push_opt_line(&mut story_lines, "Setting", s.setting.as_deref());
    push_opt_line(&mut story_lines, "Story audience", s.audience.as_deref());
    push_opt_line(&mut story_lines, "Theme", s.theme.as_deref());
    push_list_line(&mut story_lines, "Genre", &s.genre);
    push_list_line(&mut story_lines, "Motifs", &s.motifs);
    push_opt_line(&mut story_lines, "Arc", s.arc.as_deref());
    push_opt_line(&mut story_lines, "Opening", s.opening.as_deref());
    push_opt_line(&mut story_lines, "Chronology", s.chronology.as_deref());
    push_opt_line(&mut story_lines, "Focalization", s.focalization.as_deref());
    push_opt_line(
        &mut story_lines,
        "Default focalizer",
        s.focalizer.as_deref(),
    );
    push_opt_line(&mut story_lines, "Narrator", s.narrator.as_deref());
    push_opt_line(&mut story_lines, "Default teller", s.teller.as_deref());
    push_opt_line(&mut story_lines, "Ending", s.ending.as_deref());
    for w in &s.words {
        story_lines.push(format!("- Story notes: {w}"));
    }
    push_examples(&mut story_lines, &s.examples, &s.example_overrides);
    story_lines.push("- Planned beats:".to_owned());
    for (idx, beat) in plan.beats.iter().enumerate() {
        let mut parts = vec![format!(
            "  {}. id={} turn={} ({})",
            idx + 1,
            beat.id,
            beat.turn,
            beat.about
        )];
        if let Some(role) = &beat.outline_role {
            parts.push(format!("role={role}"));
        }
        if !beat.who.is_empty() {
            parts.push(format!("who=[{}]", beat.who.join(", ")));
        }
        if let Some(v) = &beat.goal {
            parts.push(format!("goal={v}"));
        }
        if let Some(v) = &beat.obstacle {
            parts.push(format!("obstacle={v}"));
        }
        if let Some(v) = &beat.outcome {
            parts.push(format!("outcome={v}"));
        }
        if let Some(v) = &beat.picture {
            parts.push(format!("picture={v}"));
        }
        if let Some(v) = &beat.feel {
            parts.push(format!("feel={v}"));
        }
        if let Some(v) = &beat.viewer_knows {
            parts.push(format!("viewer-knows={v}"));
        }
        if let Some(v) = &beat.plotline {
            parts.push(format!("plotline={v}"));
        }
        if let Some(v) = &beat.place {
            parts.push(format!("place={v}"));
        }
        if let Some(v) = &beat.time {
            parts.push(format!("time={v}"));
        }
        if let Some(v) = &beat.focalizer {
            parts.push(format!("focalizer={v}"));
        }
        if let Some(v) = &beat.teller {
            parts.push(format!("teller={v}"));
        }
        for (fid, note) in &beat.example_overrides {
            parts.push(format!("{fid}={note}"));
        }
        story_lines.push(parts.join("; "));
    }
    let story_sec = wrap_section(
        "Story design (cdss)",
        "story_design",
        &story_lines.join("\n"),
        use_xml,
    );

    // 5. Outline structure (cdso), if supplied.
    let o = &desc.outline;
    let outline_sec = if o.has_entry {
        let mut lines = Vec::new();
        if let Some(name) = &o.description_name {
            lines.push(format!("- Description: {name}"));
        }
        push_list_line(&mut lines, "Character", &o.character);
        push_opt_line(&mut lines, "Signature", o.signature.as_deref());
        push_list_line(&mut lines, "Never", &o.never);
        push_opt_line(&mut lines, "Aim", o.aim.as_deref());
        push_opt_line(&mut lines, "Progression", o.progression.as_deref());
        push_opt_line(&mut lines, "Flow", o.flow.as_deref());
        for part in &o.parts {
            let role = part.role.as_deref().unwrap_or("unspecified");
            let mut line = format!("- Part {} (role={role}): {}", part.id, part.about.trim());
            for (fid, note) in &part.example_overrides {
                let _ = write!(line, "; {fid}={note}");
            }
            lines.push(line);
        }
        for w in &o.words {
            lines.push(format!("- Outline notes: {w}"));
        }
        push_examples(&mut lines, &o.examples, &o.example_overrides);
        Some(wrap_section(
            "Outline structure (cdso)",
            "outline",
            &lines.join("\n"),
            use_xml,
        ))
    } else {
        None
    };

    // 6. Tone description (cdst via cgs-tone).
    let mut tone_body = String::new();
    let _ = writeln!(tone_body, "- Description: {}", desc.tone_description_name);
    if let Some(lang) = plan.language.as_deref() {
        let _ = writeln!(tone_body, "- Order language: {lang}");
    }
    desc.tone.write_instructions(&mut tone_body);
    for w in &desc.tone_words {
        let _ = writeln!(tone_body, "- Tone notes: {w}");
    }
    let empty_overrides = std::collections::BTreeMap::new();
    let mut ex_lines = Vec::new();
    push_examples(&mut ex_lines, &desc.tone_examples, &empty_overrides);
    for line in ex_lines {
        tone_body.push_str(&line);
        tone_body.push('\n');
    }
    let tone_sec = wrap_section(
        "Tone design (cdst)",
        "tone_design",
        tone_body.trim_end(),
        use_xml,
    );

    // 7. Attached inputs with their roles.
    let inputs_sec = if !inputs.is_empty() {
        let in_lines: Vec<String> = inputs
            .iter()
            .map(|i| format!("- {} ({}): {}", i.path, i.media_type, i.role))
            .collect();
        Some(wrap_section(
            "Input files",
            "inputs",
            &in_lines.join("\n"),
            use_xml,
        ))
    } else {
        None
    };

    // 8. Output contract.
    let output_lines = [
        cgs::answer::shape_of::<WrittenStory>(),
        "Each beat id must be lowercase letters/digits/hyphens (never \"beat\"), and each beat must anchor on a concrete observable picture and active prose."
            .to_owned(),
    ];
    let output_sec = wrap_section(
        "Output format",
        "output_format",
        &output_lines.join("\n"),
        use_xml,
    );

    if let Some(s) = person_sec {
        sections.push(s);
    }
    if context_first {
        if let Some(s) = brand_sec {
            sections.push(s);
        }
        sections.push(story_sec);
        if let Some(s) = outline_sec {
            sections.push(s);
        }
        sections.push(tone_sec);
        if let Some(s) = inputs_sec {
            sections.push(s);
        }
        sections.push(brief_sec);
    } else {
        sections.push(brief_sec);
        if let Some(s) = brand_sec {
            sections.push(s);
        }
        sections.push(story_sec);
        if let Some(s) = outline_sec {
            sections.push(s);
        }
        sections.push(tone_sec);
        if let Some(s) = inputs_sec {
            sections.push(s);
        }
    }
    sections.push(output_sec);
    // The root's words for a second try, at the very end and as they are.
    if let Some(again) = again {
        sections.push(again.to_owned());
    }

    sections.join("\n\n")
}
