"""Builds every library part through the MCP server, looks at them, and exports the exact ones as STEP.

Usage: python tools/library_smoke.py <path-to-cincel-mcp-exe> <output-dir>
"""

import os
import sys

from mcp_smoke import Client

HARDWARE = """
part("hex", lib.bolt({ size: "M8", length: 30 }).move(-40, 0, 30), { color: "#aab" });
part("socket", lib.bolt({ size: "M6", length: 25, head: "socket" }).move(-20, 0, 25), { color: "#333" });
part("flat", lib.bolt({ size: "M5", length: 20, head: "countersunk" }).move(0, 0, 20), { color: "#aab" });
part("nut", lib.nut({ size: "M8" }).move(-40, 25, 0), { color: "#aab" });
part("washer", lib.washer({ size: "M8" }).move(-20, 25, 0), { color: "#aab" });
const bearing = lib.bearing({ size: "608" });
part("outer", bearing.outer.move(20, 25, 0), { color: "#ccc" });
part("inner", bearing.inner.move(20, 25, 0), { color: "#ccc" });
part("balls", bearing.balls.move(20, 25, 0), { color: "#888" });
part("gear", lib.gear({ module: 1.5, teeth: 24, width: 8, bore: 8 }).move(60, 0, 0), { color: "#c93" });
part("spring", lib.spring({ radius: 6, wire: 1, pitch: 4, turns: 6 }).move(20, -25, 0), { color: "#777" });
const hinge = lib.hinge({ length: 60, width: 20, thickness: 2, angle: 120 });
part("leaf_a", hinge.leafA.move(-20, -40, 10), { color: "#b87" });
part("leaf_b", hinge.leafB.move(-20, -40, 10), { color: "#b87" });
part("pin", hinge.pin.move(-20, -40, 10), { color: "#666" });
part("threaded", lib.bolt({ size: "M6", length: 16, thread: true }).move(40, 40, 16), { color: "#aab" });
"""

PROPS = """
const box1 = lib.enclosure({ size: [120, 80, 50], wall: 2.5, corner: 8 });
part("box", box1.body, { color: "#4a8" });
part("box_lid", box1.lid.move(0, 0, 30), { color: "#7c9" });
const barrel = lib.barrel({ height: 160, radius: 50 });
part("barrel", barrel.body.move(150, 0, 0), { color: "#a6703c" });
part("hoops", barrel.hoops.move(150, 0, 0), { color: "#444" });
const door = lib.door({ width: 90, height: 210, thickness: 4 });
part("door", door.leaf.move(-150, 0, 0), { color: "#8b5a2b" });
part("handle", door.handle.move(-150, 0, 0), { color: "#d4af37", metallic: 1 });
part("stairs", lib.stairs({ steps: 6, rise: 17.5, run: 28, width: 90 }).move(0, 100, 0), { color: "#bbb" });
part("open_stairs", lib.stairs({ steps: 6, rise: 17.5, run: 28, width: 90, open: true }).move(120, 100, 0), { color: "#a87" });
"""

BAD = 'part("x", lib.bolt({ size: "M7" }));'


def look(client, script, output_dir, image):
    client.call("run", {"script": script})
    client.call("look", {"views": ["iso", "front", "top"], "size": 600})
    with open(os.path.join(output_dir, image), "wb") as file:
        file.write(client.images[-1])


def main():
    executable, output_dir = sys.argv[1], sys.argv[2]
    os.makedirs(output_dir, exist_ok=True)
    client = Client(executable, cwd=output_dir)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    look(client, HARDWARE, output_dir, "hardware.png")
    client.call("export", {"path": os.path.join(output_dir, "hardware.step")})
    look(client, PROPS, output_dir, "props.png")
    client.call("export", {"path": os.path.join(output_dir, "props.glb")})
    client.call("run", {"script": BAD})


main()
