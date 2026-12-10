# Cincel

Headless 3D modeling for AI agents. An agent writes a short TypeScript script; Cincel builds exact
solids, answers in a few lines, draws previews the agent can read sizes from, and exports GLB, STL
and STEP that game engines, printers and CAD programs open.

[Leer en español](README.es.md)

```ts
// A box with a lid and four screw holes.
const shell = box(60, 40, 20).cut(box(56, 36, 20).move(0, 0, 2));
const screws = [-1, 1].flatMap((x) => [-1, 1].map((y) => cylinder(1.5, 10).move(x * 25, y * 15, 0)));
part("body", shell.move(0, 0, 10), { color: "#4a7" });
part("lid", box(60, 40, 3).cut(screws).move(0, 0, 21.5));
expect("lid").touches("body").holes(4);
```

```text
v0 ok 7ms mm | +2 | 376 tris
+ body 60x40x20 at [0,0,10] vol 11710
+ lid 60x40x3 at [0,0,21.5] vol 7117 holes 4
touch: body-lid
checks 2/2 ok
```

## Why

- **Short replies.** Every answer without an image fits in 150 tokens: what changed, what touches
  what, which checks failed and on which line. Unchanged parts are counted, never listed.
- **Exact and robust.** Booleans run on Manifold; fillets, chamfers, shells and STEP export use
  exact surfaces.
- **Errors an agent can fix in one try.** Each error names the line in the agent's script and, when
  it can, the fix.
- **Game-ready.** Profiles for Roblox, Unity, Godot, 3D printing and Minecraft Java set units,
  origin, triangle limits, levels of detail and colliders. See [docs/exports.md](docs/exports.md).
- **Deterministic.** The same script gives the same bytes on Windows, Linux, macOS and in the
  browser.
- **Small and open.** One binary of about 15 MB, no GPU, no Python, no network. MIT or Apache-2.0;
  every dependency is open source and none is GPL.

## Install

From an MCP client, Claude Code for example:

```sh
claude mcp add cincel -- npx -y cincel mcp
```

Other clients (`mcpServers` in their settings):

```json
{ "mcpServers": { "cincel": { "command": "npx", "args": ["-y", "cincel", "mcp"] } } }
```

From a shell: `npx cincel model.ts --export model.glb`. In a browser or Node without a native
binary: [`@cincel-3d/engine`](npm/engine/README.md) (WebAssembly). From source:
`cargo install --path crates/cincel-cli`.

## MCP tools

| Tool | What it does |
| --- | --- |
| `run` | Runs a script, or edits to the last one, as one undoable version; replies with the delta. |
| `look` | Several orthographic views tiled in one PNG, with each view's scale. |
| `measure` | One part's exact facts, or the gap, overlap and alignment between two parts. |
| `history` | Lists versions, undoes, checks out a version or saves a label. |
| `export` | Writes GLB, STL (one file per part with `{part}`), STEP or Minecraft models. |
| `profile` | Shows or switches the target: general, roblox, unity, godot, impresion-3d, minecraft-java-*. |
| `reference` | Opens concept art, calibrates its views and compares the model's outline with it. |

The script API is one file of TypeScript declarations,
[crates/cincel-script/src/api.d.ts](crates/cincel-script/src/api.d.ts): primitives, booleans,
sweeps and lofts, exact fillets and shells, subdivision, implicit fields for organic shapes, a
library of standard hardware and props, and `expect` checks.

## Benchmarks

Measured on a laptop (AMD Ryzen 7 7840HS, Windows 11) with `cincel-bench engine`; raw results in
[bench/results](bench/results).

| Goal | Result |
| --- | --- |
| Booleans never fail | 0 failures in 4,200 operations: 2,400 random boxes and curved solids (aligned, rotated, touching) and 1,800 on 200 Thingi10K models |
| Edits under 10 ms | 4.2–6.2 ms to re-run a script after a number changes |
| 512 px preview under 5 ms | 3.8 ms |
| Replies at most 150 tokens | at most about 134 (estimated at 3 characters per token) |
| Same bytes everywhere | repeated runs give identical GLB and STL; the WebAssembly build gives the native engine's bytes |
| GLB opens everywhere | 80 exports (every profile and option) pass the Khronos glTF validator with no errors or warnings; Godot 4.7 imports all 80 with the exported meshes, triangles, bodies and shapes |

The AI benchmark ([bench/README.md](bench/README.md)) gives the same 16 published tasks, plus 5 hidden ones kept outside the repository (exact parts, game
props from concept art, assemblies and edits) to an agent driving Cincel, Blender, three.js,
CadQuery or Forma, and grades every answer by volume IoU, per-part IoU and Chamfer distance against
a reference. Results with real models will be published here once they are run.

## Repository

| Folder | Contents |
| --- | --- |
| `crates/` | The engine, one crate per responsibility (kernel, graph, script, session, render, export, …). |
| `crates/cincel-cli` | The `cincel` binary: `cincel mcp` and `cincel <script>`. |
| `crates/cincel-wasm`, `npm/` | The WebAssembly build and the npm packages. |
| `bench/` | Engine and AI benchmarks; see [bench/README.md](bench/README.md). |
| `docs/` | Format notes. |

Build and test with `cargo test --workspace --release`. Releases are built and published by
[.github/workflows/release.yml](.github/workflows/release.yml) when a `vX.Y.Z` tag is pushed.

## License

MIT ([LICENSE-MIT](LICENSE-MIT)) or Apache-2.0 ([LICENSE-APACHE](LICENSE-APACHE)), at your choice.
