# cgss: stories

**Structured story arcs and beat prose.** Generates `story.arc` works via `cai` (`text-generation`) or directly from `brief.written` supplied by the caller running the skill, rendering canonical `story.json` (`role: "story"`, `application/json`), readable `story.md` (`role: "story"`, `text/markdown`), and ordered `Place` `"beat"` / `"beat:<id>"` `marks`.

## What `cgss` makes

| Kind | Role |
|---|---|
| `story.arc` | Medium-independent dramatic spine (`characters`, `conflict`, `stakes`, `change`, `grounding`, `motifs`, `arc`, `opening`, `chronology`, `focalization`, `narrator`, `ending`) and ordered beats with concrete `picture`s, `feel`, `viewerKnows`, prose, and beat `marks`. |

Every run writes:
- `story.json` (`role: "story"`, `application/json`): structured story and beat metadata for downstream generators (`cgso`, `cgst`, `cgsd`, `cgsk`, `cgsl`).
- `story.md` (`role: "story"`, `text/markdown`): verbatim heading-and-prose rendering measured by text quality checks.

Without `cdss` or `cdst` entries, `cgss` uses `cgss-neutral-arc` and `cgss-neutral-tone` (and applies optional `cdsb`/`cdso` entries when present).

## What `cgss` does not make (and where its border is)

- **Work outlines, slide counts, and time/word budgets**: `cgso` (`outline.plan`).
- **Final articles, spoken scripts, and short copy**: `cgst` (`text.passage`, `text.short`, `text.script`).
- **Comedic mechanisms and punchlines**: `cgsh` (`humour.*`).
- **User flows across interfaces**: `cgsj` (`journey.funnel`).
- **Audio, images, film, and live keynotes**: `cgsa`, `cgsi`, `cgsf`, `cgsm`, `cgsk`, `cgsl`.

## Layout

| Path | Holds |
|---|---|
| [skill/README.md](skill/README.md) | How to check `works/` first, choose `cai` vs `written`, and write a `story.arc` brief |
| [skill/mistakes.md](skill/mistakes.md) | Typical story defects (critic only, never maker) |
| [uses.toml](uses.toml) | Every `cdsb`, `cdss`, `cdso`, and `cdst` field followed by `cgss` and how |
| [orders/](orders/) | 10 ordinary orders verified by `cgs conform --generator` |
| [schema/](schema/) | JSON Schema (2020-12) for `story.arc` |
| [src/](src/) | Generator library, brief schema, design mapper, story planner, prompt compiler, renderer, checks, and CLI |
| [works/README.md](works/README.md) | Stored works (empty in source; populated when orders run) |

## Sources

Checks and notes here cite work of others by a short path. The repositories:

| Cited as | By | Licence | Address |
|---|---|---|---|
| `one-shot` | Imaginative Prompting | MIT | https://github.com/Imaginative-Prompting/one-shot |
| `most-satisfying-animation` (`msa-*`) | Imaginative Prompting | code MIT, texts CC BY 4.0 | https://github.com/Imaginative-Prompting/most-satisfying-animation |
