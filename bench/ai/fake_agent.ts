// Stand-in model for testing the harness without any API: it answers each task in one tool call,
// with the reference script on Cincel and with a box of the reference's bounds on the script
// systems. It checks the plumbing (servers, exports, grading), never a system's quality.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Agent, AgentOutcome, Brief, Limits } from "./agent.ts";
import { emptyUsage } from "./pricing.ts";
import type { ToolBox } from "./toolbox.ts";

interface Bounds {
  center: number[];
  size: number[];
}

/** Bounds of every binary STL in a folder: 80-byte header, count, then 50 bytes per triangle. */
function folderBounds(folder: string): Bounds {
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  for (const name of readdirSync(folder)) {
    const bytes = readFileSync(join(folder, name));
    const corners = bytes.readUInt32LE(80) * 3;
    for (let corner = 0; corner < corners; corner++) {
      const triangle = Math.floor(corner / 3);
      for (let axis = 0; axis < 3; axis++) {
        const value = bytes.readFloatLE(84 + triangle * 50 + 12 + (corner % 3) * 12 + axis * 4);
        low[axis] = Math.min(low[axis], value);
        high[axis] = Math.max(high[axis], value);
      }
    }
  }
  return { center: low.map((value, axis) => (value + high[axis]) / 2), size: low.map((value, axis) => high[axis] - value) };
}

function boxScript(system: string, { center: [x, y, z], size: [w, d, h] }: Bounds): string {
  switch (system) {
    case "blender":
      return [
        "import os, bpy",
        "bpy.ops.object.select_all(action='SELECT')",
        "bpy.ops.object.delete()",
        `bpy.ops.mesh.primitive_cube_add(size=1, location=(${x}, ${y}, ${z}), scale=(${w}, ${d}, ${h}))`,
        "bpy.ops.object.transform_apply(scale=True)",
        "bpy.context.object.name = 'box'",
        "os.makedirs('answer', exist_ok=True)",
        "bpy.ops.wm.stl_export(filepath='answer/', use_batch=True, global_scale=1.0)",
      ].join("\n");
    case "cadquery":
      return [
        "import os, cadquery as cq",
        "os.makedirs('answer', exist_ok=True)",
        `cq.exporters.export(cq.Workplane().box(${w}, ${d}, ${h}).translate((${x}, ${y}, ${z})), 'answer/box.stl')`,
      ].join("\n");
    case "threejs":
      return [
        "import * as THREE from 'three';",
        "import { STLExporter } from 'three/addons/exporters/STLExporter.js';",
        "import { mkdirSync, writeFileSync } from 'node:fs';",
        `const mesh = new THREE.Mesh(new THREE.BoxGeometry(${w}, ${d}, ${h}));`,
        `mesh.position.set(${x}, ${y}, ${z});`,
        "mesh.updateMatrixWorld();",
        "mkdirSync('answer', { recursive: true });",
        "writeFileSync('answer/box.stl', Buffer.from(new STLExporter().parse(mesh, { binary: true }).buffer));",
      ].join("\n");
    default:
      throw new Error(`the fake agent has no answer for system "${system}"`);
  }
}

export class FakeAgent implements Agent {
  readonly model = "fake";
  private readonly system: string;
  private readonly reference: string;

  constructor(system: string, reference: string) {
    this.system = system;
    this.reference = reference;
  }

  async solve(_brief: Brief, box: ToolBox, _folder: string, _limits: Limits): Promise<AgentOutcome> {
    const started = Date.now();
    const replies = [];
    if (this.system === "cincel") {
      const script = readFileSync(join(dirname(this.reference), "reference.ts"), "utf8");
      replies.push(await box.call("run", { script }), await box.call("export", { path: "answer/{part}.stl" }));
    } else {
      replies.push(await box.call("run_script", { code: boxScript(this.system, folderBounds(this.reference)) }));
    }
    const toolErrors = replies.filter((reply) => reply.isError).length;
    return {
      usage: emptyUsage(), turns: replies.length, toolCalls: replies.length, toolErrors, stop: "done",
      seconds: (Date.now() - started) / 1000, transcript: replies,
    };
  }
}
