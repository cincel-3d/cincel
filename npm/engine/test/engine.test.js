// @cincel-3d/engine in Node: scripts run, errors name their line, and exports are byte-identical to
// the native engine's (design principle 6). Needs `npm run build`; the byte comparison also needs
// the native CLI, found through CINCEL_CLI.

import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Cincel, CincelScriptError, apiDeclarations } from "../index.js";

const EXAMPLE = fileURLToPath(new URL("../../../examples/torreta.ts", import.meta.url));
const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47];

test("a script runs, reports and exports", async () => {
  const cincel = await Cincel.create();
  const report = cincel.run('part("block", box(10, 20, 30));');
  assert.match(report, /block/);
  assert.match(cincel.measure("block"), /10/);
  const picture = cincel.look({ views: ["iso"], size: 128 });
  assert.deepEqual([...picture.png.slice(0, 4)], PNG_SIGNATURE);
  assert.match(picture.caption, /128x128 px/);
  assert.equal(new TextDecoder().decode(cincel.exportGlb().slice(0, 4)), "glTF");
  assert.match(cincel.exportStep(), /^ISO-10303-21;/);
  cincel.free();
});

test("errors name the script line and the session survives them", async () => {
  const cincel = await Cincel.create();
  cincel.run('part("a", box(1, 1, 1));');
  assert.throws(() => cincel.run("const size = 2;\nconst b = box(size, size);\npart(\"b\", b.missing());"), (error) => {
    assert.ok(error instanceof CincelScriptError);
    assert.match(error.message, /^L3 /);
    return true;
  });
  assert.throws(() => cincel.run("let x: number = ;"), /syntax error/);
  assert.match(cincel.measure("a"), /1/);
  cincel.free();
});

test("lazy namespaces load inside the script's realm", async () => {
  const cincel = await Cincel.create();
  const report = cincel.run('part("bolt", lib.bolt({ size: "M6", length: 20 }));');
  assert.match(report, /bolt/);
  cincel.free();
});

test("runs share no globals", async () => {
  const cincel = await Cincel.create();
  cincel.run('globalThis.leaked = 1; part("a", box(1, 1, 1));');
  assert.doesNotThrow(() => cincel.run('if (globalThis.leaked) throw new Error("leak"); part("a", box(2, 2, 2));'));
  cincel.free();
});

test("the API declarations ship with the package", async () => {
  assert.match(await apiDeclarations(), /declare function box/);
});

test("GLB and STL bytes equal the native engine's", { skip: process.env.CINCEL_CLI ? false : "set CINCEL_CLI to the native cincel binary" }, async () => {
  const folder = mkdtempSync(join(tmpdir(), "cincel-engine-"));
  const glb = join(folder, "native.glb");
  const stl = join(folder, "native.stl");
  execFileSync(process.env.CINCEL_CLI, [EXAMPLE, "--export", glb, "--export", stl]);
  const cincel = await Cincel.create();
  cincel.run(readFileSync(EXAMPLE, "utf8"));
  assert.ok(Buffer.from(cincel.exportGlb()).equals(readFileSync(glb)), "GLB differs from the native engine's");
  assert.ok(Buffer.from(cincel.exportStl()).equals(readFileSync(stl)), "STL differs from the native engine's");
  cincel.free();
});
