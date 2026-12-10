// How the script server runs each comparison system's code: interpreter, file name, and the tool
// text the model reads. Paths can be overridden with BLENDER and CADQUERY_PYTHON.

import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export interface Runtime {
  /** The interpreter this runtime needs, and the variable that points elsewhere. */
  executable: string;
  setting: string;
  description: string;
  codeHint: string;
  scriptFile: string;
  command(folder: string, script: string): { command: string; args: string[] };
  /** Drops the interpreter's own banner lines so the model reads only its program's output. */
  cleanOutput(stdout: string): string;
}

const LOCAL_APP_DATA = process.env.LOCALAPPDATA ?? "";
const BLENDER = process.env.BLENDER ?? "C:/Program Files/Blender Foundation/Blender 5.2/blender.exe";
const CADQUERY_PYTHON = process.env.CADQUERY_PYTHON ?? join(LOCAL_APP_DATA, "cincel/cadquery-venv/Scripts/python.exe");
const BLENDER_SCENE = "scene.blend";
const BLENDER_WRAPPER = "run_in_blender.py";
const PICTURES = "PNG files your code writes into the working folder come back to you as images.";

// Runs the model's file, then saves the scene even after an error, as a live Blender session keeps
// whatever the failed script already changed.
const WRAPPER_SOURCE = `import bpy, os, sys
script = sys.argv[sys.argv.index("--") + 1]
try:
    exec(compile(open(script, encoding="utf8").read(), script, "exec"), {"__name__": "__main__"})
finally:
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(os.getcwd(), "${BLENDER_SCENE}"))
`;

const BLENDER_NOISE = [/^Blender \d/, /^Read blend:/, /^Info: Saved/, /^Blender quit/, /^Saving /, /^$/];

const blender: Runtime = {
  executable: BLENDER,
  setting: "BLENDER",
  description:
    "Run Python in Blender 5.2 (bpy), headless. The scene persists between calls (saved after each call, " +
    `even one that fails); the first call starts from Blender's factory scene. ${PICTURES}`,
  codeHint: "Python source using bpy",
  scriptFile: "script.py",
  command(folder, script) {
    writeFileSync(join(folder, BLENDER_WRAPPER), WRAPPER_SOURCE);
    const scene = existsSync(join(folder, BLENDER_SCENE)) ? [BLENDER_SCENE] : [];
    return {
      command: BLENDER,
      args: ["--background", "--factory-startup", ...scene, "--python-exit-code", "1", "--python", BLENDER_WRAPPER, "--", script],
    };
  },
  cleanOutput: (stdout) => stdout.split(/\r?\n/).filter((line) => !BLENDER_NOISE.some((noise) => noise.test(line))).join("\n"),
};

const cadquery: Runtime = {
  executable: CADQUERY_PYTHON,
  setting: "CADQUERY_PYTHON (a Python with `pip install cadquery`)",
  description: `Run a Python script with CadQuery 2 (import cadquery as cq). Each call is a fresh process: rebuild the whole model every time. ${PICTURES}`,
  codeHint: "Python source using cadquery",
  scriptFile: "script.py",
  command: (_folder, script) => ({ command: CADQUERY_PYTHON, args: [script] }),
  cleanOutput: (stdout) => stdout,
};

const threejs: Runtime = {
  executable: process.execPath,
  setting: "the Node running the benchmark",
  description:
    "Run an ES module in Node 24 with three.js r187. Importable: 'three', 'three/addons/...' (e.g. " +
    "'three/addons/exporters/STLExporter.js'), 'three-bvh-csg' (Brush, Evaluator, ADDITION, SUBTRACTION, " +
    "INTERSECTION) and 'three-mesh-bvh', plus node:fs. Each call is a fresh process. There is no WebGL, so no rendering.",
  codeHint: "JavaScript ES module source",
  scriptFile: "script.mjs",
  command: (_folder, script) => ({ command: process.execPath, args: [script] }),
  cleanOutput: (stdout) => stdout,
};

export const RUNTIMES: Record<string, Runtime> = { blender, cadquery, threejs };
