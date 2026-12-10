"""Drives the MCP server through implicit fields: smooth blends, symmetry, noise and carving, then
checks that STEP export refuses a field part with its line.

Usage: python tools/field_smoke.py <path-to-cincel-mcp-exe> <output-dir>
"""

import os
import sys

from mcp_smoke import Client

SCRIPT = """
const body = field.ellipsoid(22, 14, 12).move(0, 0, 22);
const head = field.sphere(10).move(24, 0, 34);
const leg = field.capsule([12, 9, 18], [14, 12, 0], 3.5);
const legs = leg.blend(leg.move(-24, 0, 0), 2).symmetric("y");
const ear = field.cone(4, 0.5, 9).rotate(-20, 0, 0).move(26, 5, 45).symmetric("y");
const creature = body.blend(head, 8).blend(legs, 5).blend(ear, 3).carve(field.sphere(2.5).move(33, 4, 36).symmetric("y"), 1);
part("creature", creature.solid({ name: "creature" }), { color: "#d9a066" });
const rock = field.box(30, 24, 18, { round: 6 }).noise(2.5, 9, 4).move(-60, 0, 9);
part("rock", rock.solid({ name: "rock" }), { color: "#8a8580" });
const bone = field.capsule([-12, 0, 0], [12, 0, 0], 2.5)
  .blend(field.sphere(4).move(-13, 2.5, 0), 2).blend(field.sphere(4).move(-13, -2.5, 0), 2)
  .blend(field.sphere(4).move(13, 2.5, 0), 2).blend(field.sphere(4).move(13, -2.5, 0), 2).move(0, -45, 4);
part("bone", bone.solid({ name: "bone" }).cut(box(60, 60, 10).move(0, -45, -5)), { color: "#eee" });
const mug = field.cylinder(12, 26, { round: 3 }).carve(field.cylinder(10, 26, { round: 2 }).move(0, 0, 4), 1)
  .blend(field.torus(7, 2).rotate(90, 0, 0).move(13, 0, 0), 1.5).move(0, 50, 13);
part("mug", mug.solid({ name: "mug" }), { color: "#4477aa" });
"""

FINE = """
part("ball", field.sphere(10).solid({ cell: 0.001 }));
"""


def main():
    executable, output_dir = sys.argv[1], sys.argv[2]
    os.makedirs(output_dir, exist_ok=True)
    client = Client(executable, cwd=output_dir)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("run", {"script": SCRIPT})
    client.call("look", {"views": ["iso", "front", "top"], "size": 512})
    with open(os.path.join(output_dir, "fields.png"), "wb") as file:
        file.write(client.images[-1])
    client.call("export", {"path": os.path.join(output_dir, "fields.glb")})
    client.call("export", {"path": os.path.join(output_dir, "fields.step")})
    client.call("run", {"script": FINE})


main()
