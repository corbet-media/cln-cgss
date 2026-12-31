//! The `cgss` implementation of `cgs::kit::Generator` (`story.arc`).

use std::collections::BTreeMap;

use cgs::descriptions::Uses;
use cgs::kit::{Check, Generator, InputBlob, Made, MadeOutput, Make, caller_written_value};
use cgs::models::{Ask, CommonRules, ModelInput, ModelProfile, Want, common_rules};
use cgs::noun::{
    By, CheckDecl, Declaration, Determinism, KindDecl, Mark, MarkDecl, MarkKind, MarkPosition,
    Rights, Styles,
};
use cgs::{CONTRACT, Refusal, Result};
use serde_json::{Map, Value, json};

use crate::brief::{self, BriefRights, KIND_STORY, StoryBrief, WrittenStory};
use crate::checks;
use crate::plan::{self, StoryPlan};
use crate::prompt::{self, PromptProfile};
use crate::render;
use crate::style::ResolvedDescription;

pub const USES_TOML: &str = include_str!("../uses.toml");
pub const MISTAKES_MD: &str = include_str!("../skill/mistakes.md");

/// Story generator (`story.arc`): calls `cai` `text-generation` or accepts `brief.written`.
pub struct Story;

impl Generator for Story {
    fn declaration(&self) -> Declaration {
        Declaration {
            contract: CONTRACT,
            letter: "s".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            kinds: vec![KindDecl {
                kind: KIND_STORY.to_owned(),
                brief: brief::schema_for(KIND_STORY).expect("valid story schema"),
                styles: Styles::none(),
                presets: BTreeMap::new(),
                determinism: Determinism::Recorded,
                needs: Vec::new(),
                marks: vec![MarkDecl::new("beat", MarkKind::Place)],
                rough: true,
            }],
            checks: checks::CHECKS
                .iter()
                .map(|&(id, code)| CheckDecl {
                    id: id.to_owned(),
                    code,
                    answers: checks::cdsq_answers(id),
                })
                .collect(),
        }
    }

    fn corrects_itself(&self) -> bool {
        false
    }

    /// The rules `prompt::compile` and the call around it follow. Not among them:
    /// `think-less-for-long-outputs`, because a brief may ask for up to 32 beats and the prompt says
    /// nothing about reasoning; and `few-shot-consistent-format`, because the answer form shows one
    /// example, not a few varied ones.
    fn prompting_rules(&self) -> &'static [&'static str] {
        &[
            // The prompt never asks for plans or reasoning; the beat plan is made by code.
            "skip-visible-cot",
            // No tools are declared; the story is asked for as a JSON reply, not as a tool call.
            "no-raw-json-tool-calls",
            // Sections are joined with blank lines; no tool calls follow them.
            "separate-pre-tool-instructions",
            // Length is a number of beats; no number of words is ever set.
            "no-fixed-length-targets",
            // Brief, descriptions, planned beats, person's words and faults all stand in the prompt.
            "supply-needed-context",
            // Code plans the beats; one request then writes the one story.
            "decompose-complex-tasks",
            // `compile` puts every section into a tag of its name when a sheet has this rule.
            "use-xml-tags",
        ]
    }

    fn uses(&self) -> Result<Option<Uses>> {
        Uses::from_toml(USES_TOML).map(Some)
    }

    fn mistakes(&self) -> Result<Option<String>> {
        Ok(Some(MISTAKES_MD.to_owned()))
    }

    fn build_commit(&self) -> Option<&'static str> {
        option_env!("CGS_BUILD_COMMIT")
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        checks::all()
    }

    fn assemble(&self, make: &Make<'_>) -> Result<Made> {
        if make.order.kind != KIND_STORY {
            return Err(Refusal::invalid(format!(
                "cgss makes no kind {:?}",
                make.order.kind
            )));
        }

        let mut brief = StoryBrief::from_map(&make.order.brief)?;
        let caller_val = caller_written_value(make)?;
        let mut desc =
            ResolvedDescription::from_entries(make.entries, make.order.language.as_deref())?;

        if caller_val.is_some()
            && let Some(written) = brief.written.take()
        {
            let plan = plan::build_plan(
                &brief,
                &desc,
                make.person_words,
                make.order.rough,
                make.order.language.as_deref(),
            );
            let lang = plan
                .language
                .clone()
                .or_else(|| make.order.language.clone())
                .unwrap_or_else(|| "und".to_owned());
            let doc = render::resolve_document(written, &plan, &desc);
            let rendered = render::render_story(&doc)?;
            let settings = build_settings(&plan, &desc, true);
            let mut made = Made::written_outputs(
                vec![
                    MadeOutput {
                        role: "story".to_owned(),
                        bytes: rendered.json_bytes,
                        media_type: "application/json".to_owned(),
                        pixels: None,
                        duration_ms: None,
                    },
                    MadeOutput {
                        role: "story".to_owned(),
                        bytes: rendered.markdown.into_bytes(),
                        media_type: "text/markdown".to_owned(),
                        pixels: None,
                        duration_ms: None,
                    },
                ],
                to_cgs_rights(brief.rights),
                plan.language,
            );
            made.alt = BTreeMap::from([(
                lang,
                brief
                    .alt
                    .unwrap_or_else(|| format!("{}: {}", doc.title, doc.premise)),
            )]);
            made.settings = settings;
            made.used_fields = desc.used_fields;
            made.not_followed = desc.not_followed;
            made.marks = rendered.marks;
            return Ok(made);
        }

        // Resolve model sheet / common rules before building plan & Want so `cannot` fields
        // never leak into `plan.language`, `prompt::compile`, `Ask.want`, or `Made.language`.
        let prompting = resolve_prompting(make, &mut desc)?;
        let plan = plan::build_plan(
            &brief,
            &desc,
            make.person_words,
            make.order.rough,
            make.order.language.as_deref(),
        );
        let lang = plan
            .language
            .clone()
            .or_else(|| make.order.language.clone())
            .unwrap_or_else(|| "und".to_owned());
        let alt_text = brief
            .alt
            .clone()
            .unwrap_or_else(|| format!("{}: {}", brief.title.trim(), brief.premise.trim()));

        let settings = build_settings(&plan, &desc, false);
        let model_inputs = to_model_inputs(make.inputs);
        let compiled_prompt = prompt::compile(
            &brief,
            &plan,
            &desc,
            make.person_words,
            make.order.words.as_deref(),
            &model_inputs,
            make.again().as_deref(),
            prompting.as_ref(),
        );
        let call = make.models.ok_or_else(|| {
            Refusal::unavailable("no port to cai: story.arc without written needs --cai")
        })?;
        let ask = Ask {
            kind: "text-generation".to_owned(),
            model: prompting.selected_model(),
            brief: compiled_prompt.clone(),
            inputs: model_inputs,
            want: Some(Want {
                media_types: vec![
                    "application/json".to_owned(),
                    "text/plain".to_owned(),
                    "text/markdown".to_owned(),
                ],
                count: 1,
                language: plan.language.clone(),
                ..Want::default()
            }),
            seed: brief.seed,
        };
        let out = call.call(ask)?;
        let file = out.one()?;

        // Preserve raw model bytes on syntax or semantic faults so `versions/1/` and
        // `cgs.round.judged` record paid work, `s.format` fails with Cause::Model so a form fault
        // goes into the next round, and `s.structure` catches semantic faults.
        let (outputs, marks, final_alt) = match cgs::answer::read::<WrittenStory>(&file.bytes) {
            Ok(written) if render::validate_written_semantics(&written).is_empty() => {
                let doc = render::resolve_document(written, &plan, &desc);
                let rendered = render::render_story(&doc)?;
                let alt = if brief.alt.is_some() {
                    alt_text
                } else {
                    format!("{}: {}", doc.title, doc.premise)
                };
                (
                    vec![
                        MadeOutput {
                            role: "story".to_owned(),
                            bytes: rendered.json_bytes,
                            media_type: "application/json".to_owned(),
                            pixels: None,
                            duration_ms: None,
                        },
                        MadeOutput {
                            role: "story".to_owned(),
                            bytes: rendered.markdown.into_bytes(),
                            media_type: "text/markdown".to_owned(),
                            pixels: None,
                            duration_ms: None,
                        },
                    ],
                    rendered.marks,
                    alt,
                )
            }
            _ => {
                let placeholder = vec![Mark {
                    id: "beat".to_owned(),
                    kind: MarkKind::Place,
                    position: MarkPosition::Number(0),
                    length: None,
                    words: None,
                }];
                (
                    vec![MadeOutput {
                        role: "story".to_owned(),
                        bytes: file.bytes.clone(),
                        media_type: "application/json".to_owned(),
                        pixels: None,
                        duration_ms: None,
                    }],
                    placeholder,
                    alt_text,
                )
            }
        };

        Ok(Made {
            outputs,
            alt: BTreeMap::from([(lang, final_alt)]),
            captions: Vec::new(),
            language: plan.language,
            rights: to_cgs_rights(brief.rights),
            people: Vec::new(),
            settings,
            prompt: Some(compiled_prompt),
            seed: brief.seed,
            // `cgs::kit` overwrites `by` with `By::Model` whenever `models.call` runs.
            by: By::CODE,
            used_fields: desc.used_fields,
            not_followed: desc.not_followed,
            adjustments: Vec::new(),
            check_results: Vec::new(),
            marks,
        })
    }
}

struct ResolvedPrompting {
    sheet: Option<ModelProfile>,
    common: Option<CommonRules>,
}

impl ResolvedPrompting {
    fn as_ref(&self) -> Option<PromptProfile<'_>> {
        if let Some(s) = &self.sheet {
            Some(PromptProfile::Sheet(s))
        } else {
            self.common.as_ref().map(PromptProfile::Common)
        }
    }

    fn selected_model(&self) -> Option<String> {
        self.sheet.as_ref().map(|s| s.model.clone())
    }
}

fn resolve_prompting(make: &Make<'_>, desc: &mut ResolvedDescription) -> Result<ResolvedPrompting> {
    let mut sheets = make.sheets("text-generation")?;
    let (sheet, common) = if sheets.len() == 1 || (make.order.model.is_some() && !sheets.is_empty())
    {
        let pos = make
            .order
            .model
            .as_deref()
            .and_then(|m| sheets.iter().position(|s| s.model == m))
            .unwrap_or(0);
        let chosen = sheets.remove(pos);
        make.follow_sheet(&chosen);
        (Some(chosen), None)
    } else {
        (None, common_rules(&sheets))
    };

    let unsupported = if let Some(s) = &sheet {
        make.unsupported_for_sheet(s)
    } else if let Some(c) = &common {
        make.unsupported_for_common(c)
    } else {
        Vec::new()
    };

    for item in unsupported {
        desc.clear_followed_field(&item.category, &item.field);
        if !desc
            .not_followed
            .iter()
            .any(|existing| existing.category == item.category && existing.field == item.field)
        {
            desc.not_followed.push(item);
        }
    }

    Ok(ResolvedPrompting { sheet, common })
}

fn to_model_inputs(inputs: &BTreeMap<String, Vec<InputBlob>>) -> Vec<ModelInput> {
    let mut out = Vec::new();
    for (role, blobs) in inputs {
        for (idx, blob) in blobs.iter().enumerate() {
            let ext = match blob.descriptor.media_type.as_str() {
                "application/json" => "json",
                "text/markdown" => "md",
                "text/plain" => "txt",
                "image/png" => "png",
                "image/jpeg" => "jpg",
                _ => "bin",
            };
            out.push(ModelInput {
                path: format!("{role}/{}.{ext}", idx + 1),
                media_type: blob.descriptor.media_type.clone(),
                role: role.clone(),
                bytes: blob.bytes.clone(),
                language: None,
            });
        }
    }
    out
}

fn build_settings(
    plan: &StoryPlan,
    desc: &ResolvedDescription,
    written_by_caller: bool,
) -> Map<String, Value> {
    let mut settings = Map::new();
    settings.insert(
        "writtenBy".to_owned(),
        json!(if written_by_caller { "caller" } else { "cai" }),
    );
    if let Some(name) = &desc.brand.description_name {
        settings.insert("brandDescription".to_owned(), json!(name));
    }
    settings.insert(
        "storyDescription".to_owned(),
        json!(desc.story.description_name),
    );
    if let Some(name) = &desc.outline.description_name {
        settings.insert("outlineDescription".to_owned(), json!(name));
    }
    settings.insert(
        "toneDescription".to_owned(),
        json!(desc.tone_description_name),
    );
    settings.insert("grounding".to_owned(), json!(plan.grounding));
    settings.insert("arc".to_owned(), json!(plan.arc));
    settings.insert("opening".to_owned(), json!(plan.opening));
    settings.insert("chronology".to_owned(), json!(plan.chronology));
    settings.insert("focalization".to_owned(), json!(plan.focalization));
    settings.insert("narrator".to_owned(), json!(plan.narrator));
    settings.insert("ending".to_owned(), json!(plan.ending));
    settings.insert("plannedBeats".to_owned(), json!(plan.beats.len()));
    settings.insert("rough".to_owned(), json!(plan.rough));
    if !plan.person_words.is_empty() {
        settings.insert(
            "personWordsPriority".to_owned(),
            json!(plan.person_words.len()),
        );
    }
    settings
}

fn to_cgs_rights(r: BriefRights) -> Rights {
    Rights {
        holder: r.holder,
        license: r.license,
        territories: r.territories,
        audience: r.audience,
        third_party: Vec::new(),
    }
}
