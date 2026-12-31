---
name: cgss
description: Make structured story arcs (story.json, story.md, beat marks) via cai text-generation or written by the caller.
---

# cgss: story arcs

1. **Look at `works/` first.** Run `cgss list --store .` and `cgss find --store . <words>` to read existing stories and `works/<name>/notes.md`. An outline or story is a work like any other: several works (`cgso`, `cgst`, `cgsa`, `cgsk`) can draw on the same `story.arc`.
2. **Person's words win.** Where a derived `cdss`/`cdst` field and the person's verbatim `words` disagree, the person's words win. Never invent real-person events on `factual`, `dramatized`, or `composite` grounding.

## When to order `story.arc`

| Order here | Belongs elsewhere |
|---|---|
| What happens, characters, conflict, stakes, state change, grounding, motifs, focalization, narrator, opening, ending, and ordered beats (`story.arc`) | Work structure and section budgets (`cgso` `outline.plan`), final voiceover/article prose (`cgst`), comedic setups (`cgsh`), user funnels (`cgsj`), live slide-audio sync (`cgsk`) |

## Two ways to make a story

- **Model-made (`cai` `text-generation`)**: omit `written` in `brief`, set `zone` (`public` | `private` | `confidential`), optionally `tier`, `model`, and `seed`. Anything that costs needs an owner approval (`cgss approve`).
- **Written by caller (`written` in `brief`)**: the LLM running this skill writes the `StoryDocument` directly into `brief.written`. No model is called, the same checks run on the outputs, and the chain records `writtenBy: "caller"`.

## Brief and craft rules

- Schema lives in `schema/story.arc.brief.json` (`cgss schema story.arc`). Unknown fields and blank required fields are refused all at once.
- Every brief states `rights` (`holder`, SPDX `license`, `territories`, `audience`) — never assume rights.
- Pass descriptions via `entries` (`{"brand": "...", "story": "...", "outline": "...", "tone": "..."}`). Without them, `cgss` uses `cgss-neutral-arc` and `cgss-neutral-tone`. Unfollowed lyric/colour/budget fields are reported as `not_followed`.
- Keep **one core idea** (unless `arc = "episodic"` or `chronology = "frame"`), start **inside the story** (`opening`), anchor every beat on a concrete observable `picture` and causal `outcome`, vary `feel` across turns, and end on a real state `change` with no summary moral.
- Every beat `id` must be lowercase letters, digits, and hyphens (never `"beat"`). Each beat emits a `beat:<id>` `Place` mark at position `1..=N` beside the summary `"beat"` mark.
- Set `"rough": true` for fast structural beat placeholders with complete `marks` (rough works never spend money and `latest` never points at rough).

## Examples (`brief` payloads)

### `story.arc` (for `cai`)

```json
{
  "title": "The cracked hearth stone",
  "premise": "A proud baker keeps patching an oven stone whose scorched loaves betray her before she speaks.",
  "targetBeats": 4,
  "constraints": ["Keep Tomas as an apprentice, never a rival"],
  "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
}
```

### `story.arc` (written by caller)

```json
{
  "title": "The cracked hearth stone",
  "premise": "A proud baker keeps patching an oven stone whose scorched loaves betray her before she speaks.",
  "written": {
    "title": "The cracked hearth stone",
    "premise": "A proud baker keeps patching an oven stone whose scorched loaves betray her before she speaks.",
    "characters": ["Mara: proud baker", "Tomas: observant apprentice"],
    "conflict": "Pride against an unfixable hearth crack",
    "stakes": "Her shop's standing on market day",
    "change": "Mara admits the flaw and rebuilds in the open with Tomas",
    "grounding": "invented",
    "arc": "three-act",
    "opening": "detail-reveal",
    "chronology": "linear",
    "focalization": "internal-single",
    "focalizer": "Mara",
    "narrator": "outside",
    "ending": "resolved",
    "beats": [
      {
        "id": "crack",
        "title": "Scorched undersides",
        "turn": "inciting",
        "who": ["Mara", "Tomas"],
        "picture": "Charred loaf bottoms scraped onto a tray behind half-shut shutters.",
        "feel": "tight, evasive tension",
        "prose": "Mara scrapes the burnt crusts into a tin before Tomas turns from the scale."
      },
      {
        "id": "collapse",
        "title": "Open shutters",
        "turn": "climax",
        "who": ["Mara", "Tomas"],
        "picture": "The hearth stone splits in two; Mara unbolts the street shutters and calls Tomas in.",
        "feel": "exposed, then relieved",
        "prose": "When the stone cracks through, Mara unbolts the street shutters and hands Tomas the cold chisel."
      }
    ]
  },
  "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
}
```
