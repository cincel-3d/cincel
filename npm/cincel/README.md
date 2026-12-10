# cincel

Headless 3D modeling for AI agents. An agent writes a short TypeScript script; Cincel builds exact
solids, answers in a few lines, draws previews and exports GLB, STL and STEP that game engines and
CAD programs open.

This package installs the native `cincel` binary for your system (Windows, macOS, Linux; x64 and
arm64) and nothing else.

## Use it from an MCP client

Claude Code:

```sh
claude mcp add cincel -- npx -y cincel mcp
```

Claude Desktop, Cursor and other clients (`mcpServers` in their settings file):

```json
{ "mcpServers": { "cincel": { "command": "npx", "args": ["-y", "cincel", "mcp"] } } }
```

The server offers seven tools: `run`, `look`, `measure`, `history`, `export`, `profile` and
`reference`.

## Use it from a shell

```sh
npx cincel box.ts --export box.glb --export box.stl
```

```ts
// box.ts: a box with a lid and four screw holes
const shell = box(60, 40, 20).cut(box(56, 36, 20).move(0, 0, 2));
const screws = [-1, 1].flatMap((x) => [-1, 1].map((y) => cylinder(1.5, 10).move(x * 25, y * 15, 0)));
part("body", shell.move(0, 0, 10), { color: "#4a7" });
part("lid", box(60, 40, 3).cut(screws).move(0, 0, 21.5));
expect("lid").touches("body").holes(4);
```

For browsers and Node without a native binary, use
[`@cincel-3d/engine`](https://www.npmjs.com/package/@cincel-3d/engine) (WebAssembly).

Documentation, benchmarks and source: <https://github.com/cincel-3d/cincel>. License: MIT or
Apache-2.0, at your choice.
