# Cincel benchmark

Two benchmarks live here. The **engine benchmark** measures Cincel against its design goals
without any AI. The **AI task benchmark** gives the same modeling tasks to an AI model driving
different modeling systems, and grades what comes back.

Everything needs Node 24 or later (`npm install` once in this folder) and a release build of the
Rust tools:

```
cargo build --release -p cincel-cli -p cincel-bench
```

## Engine benchmark

```
cincel-bench engine --thingi <Thingi10K folder> --out bench/results/engine.json
npm run validate-glb -- <path to cincel>     # every GLB option through the Khronos validator
npm run godot-import -- <GLB folder>              # the same files imported by Godot 4 (headless)
```

`engine` covers random booleans, a Thingi10K subset, edit and preview latency, reply sizes and
determinism hashes. `validate-glb` exports four scenes with four game profiles and five GLB
variants each. `godot-import` checks that Godot builds the same triangles, collision shapes and
body types the export reported. Unity 6 and Roblox imports are checked by hand.

## AI task benchmark

### Tasks

Each folder in `tasks/` is one task:

| File | What it holds |
|---|---|
| `task.json` | `category` (exact, prop, assembly, edit), `level` (1–3), the `prompt`, optional `edits` (sent one by one after the model says DONE) and `checks` |
| `reference.ts` | The Cincel script that defines the right answer. `reference/` (one STL per part) is built from it on demand |
| `art.png` | Concept art for prop tasks: a hand-drawn sheet (lantern) or a sheet drawn by Blender from the reference (`node art/make_art.ts <task>`), never by Cincel's own renderer |

A hidden set with the same layout is kept outside this repository, so it cannot leak into
training data. Pass it with `--tasks tasks,<hidden folder>`.

### Systems

| Name | What the model talks to |
|---|---|
| `cincel` | The Cincel MCP server |
| `forma` | Forma's MCP server (`forma-3d` 0.4.6 through npx), used as a black box |
| `blender` | `run_script`: Python in Blender 5.2, scene kept between calls |
| `cadquery` | `run_script`: CadQuery 2 (set `CADQUERY_PYTHON` to a Python that has it) |
| `threejs` | `run_script`: three.js r187 with three-bvh-csg in Node |

Every system gets the same brief (`ai/prompts/brief.md`) plus a few lines of its own
(`ai/prompts/<system>.md`). PNG files a script writes come back to the model as images; Cincel
returns its own pictures. Each run starts a fresh server in its own working folder under `out/runs/`.

### Running

```
npm run ai -- --system cincel,blender --seeds 3
```

| Option | Default | Meaning |
|---|---|---|
| `--agent` | `api` | `api` (Claude API, needs `ant auth login` or `ANTHROPIC_API_KEY`), `claude-code` (`claude -p`, runs on a Claude subscription) or `fake` (no model; tests the harness) |
| `--model` | `claude-opus-5-5` | Model id |
| `--effort` | `high` | low, medium, high, xhigh or max |
| `--seeds` | 3 | Runs per task (the API takes no seed: these are independent repeats) |
| `--tasks` | `tasks` | Task folders, comma-separated |
| `--only` | all | Task ids, comma-separated |
| `--max-turns`, `--max-tokens`, `--max-minutes` | 80, 3 000 000, 30 | Limits per run |

The `api` agent is a plain streaming tool loop with prompt caching and no refusal fallback (a
fallback would switch models in the middle of a measured run). The `claude-code` agent sees only
the system's MCP tools, plus Read when the task has art; its token counts include Claude Code's own
prompt, so compare its numbers only with other `claude-code` runs.

Each run appends one JSON line to `results/ai/<time>-<agent>.jsonl`, and the summary is printed at
the end. `node ai/report.ts <file.jsonl>...` prints it again for any set of result files.

### Grading

`cincel-bench grade <reference folder> <answer folder>` compares the answer where it stands (no
re-alignment):

- **valid solid**: closed and consistently oriented, checked independently of the tool that made
  it. Single parts must also be edge-manifold; parts of a model may touch.
- **IoU**: volume intersection over union on a voxel grid of 128 cells across the longest side.
  Each connected piece is voxelized alone and the pieces are added up, so overlapping parts stay
  solid and an inside-out inner shell counts as a cavity.
- **Chamfer distance**: symmetric, relative to the reference's bounding-box diagonal.
- **Parts**: every reference part is paired with the answer part that overlaps it most (best pairs
  first). Props and assemblies need the right number of parts and a minimum mean part IoU, so one
  lump with the right outline does not pass.
- **Checks** from `task.json`: bodies, through-holes, bounding-box size (±0.5 mm or ±1 %).

A run passes when every check passes. Minimum IoU: 0.95 for exact parts and edits, 0.9 for
assemblies, 0.85 for props; minimum mean part IoU: 0.75 for assemblies, 0.65 for props.

### Report

Per system: pass@1 and pass@k (the unbiased estimator of Chen et al., 2021), mean IoU and Chamfer
with 95 % bootstrap intervals (failed runs count as IoU 0 and Chamfer 1), tokens, dollars and
seconds per run, pass@1 per category, and for props the design goal of DISEÑO.md §2: under
10 minutes and under 1.5 M tokens.

Prices are in `ai/pricing.ts` (Anthropic list prices; cache writes at the 5-minute rate).
