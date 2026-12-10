# @cincel-3d/engine

Cincel's 3D modeling engine compiled to WebAssembly, for browsers and Node. Run TypeScript modeling
scripts, look at the model, measure it and export GLB, STL and STEP, with no native binary and no
server. Exports are byte-identical to the native engine's on every platform.

```js
import { Cincel } from "@cincel-3d/engine";

const cincel = await Cincel.create({ units: "mm" });
console.log(cincel.run(`
  const plate = box(80, 50, 6).cut(cylinder(4, 10).move(-30, -15, 0), cylinder(4, 10).move(30, 15, 0));
  part("plate", plate, { color: "#9ab" });
  expect("plate").holes(2);
`));
// v0 ok 16ms mm | +1 | 276 tris
// + plate 80x50x6 at [0,0,0] vol 23400 holes 2
// checks 1/1 ok

const { png, caption } = cincel.look({ views: ["front", "iso"], size: 384 });
const glb = cincel.exportGlb(); // Uint8Array, ready for three.js, Babylon.js, Godot or Unity
cincel.free();
```

Scripts run in the host's own JavaScript engine, each in a fresh realm (a `vm` context in Node, a
hidden iframe in browsers), so runs share no globals. In Node a run stops after 10 s, like the native
sandbox; a browser cannot interrupt a running script, so run untrusted scripts in a Worker you can
terminate.

| Method | Returns |
| --- | --- |
| `Cincel.create({ units })` | a session; units `"mm"` (default), `"cm"`, `"m"` or `"in"` |
| `run(source)` | the short report; throws `CincelScriptError` with the line and a fix |
| `undo()`, `checkpoint(label)`, `history()` | version history |
| `measure(part, other?)` | one part's facts, or the gap or overlap between two |
| `look({ views, size, highlight, labels })` | `{ png, caption }` with each view's scale |
| `exportGlb()`, `exportStl()`, `exportStep()` | file contents |
| `apiDeclarations()` | the script API as TypeScript declarations, for editors and agents |

The script API, MCP server and benchmarks are documented at <https://github.com/cincel-3d/cincel>.
License: MIT or Apache-2.0, at your choice.
