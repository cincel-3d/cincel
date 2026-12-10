"""Drives the reference workflow over MCP like an agent: open art, calibrate, measure, model with
mistakes, compare, fix, compare again. Prints each reply with its time and size.

Usage: python tools/reference_smoke.py <path-to-cincel-mcp-exe> <art.png> <output-dir>
"""

import os
import sys

from mcp_smoke import Client

ROOF = """
const tri = extrude([[-38, 0], [38, 0], [0, 25]], 76).rotate(90, 0, 0);
const roof = tri.intersect(tri.rotate(0, 0, 90));
"""

# Blocks straight from the measured spec: no numbers typed by hand.
BLOCKOUT = """
for (const name of ["base", "glass", "roof", "handle"]) {
  const target = spec(name);
  part(name, box(...target.size).move(...target.center), { color: target.color });
}
"""

FIRST_TRY = ROOF + """
part("base", box(80, 80, 10).move(0, 0, 5), { color: "#7a5640" });
part("glass", box(60, 60, 60).move(0, 0, 40), { color: "#f0c870" });
part("roof", roof.move(0, 0, 70), { color: "#604634" });
"""


def main():
    executable, art, output_dir = sys.argv[1], sys.argv[2], sys.argv[3]
    saved = os.path.splitext(art)[0] + ".cincel.json"
    if os.path.exists(saved):
        os.remove(saved)
    client = Client(executable)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("reference", {"path": art})
    client.call("reference", {"views": ["front", "right", "top"], "known": "front x 80"})
    client.call("reference", {"measure": ["front A1:E2", "front B3:D7", "front", "top"]})
    client.call("reference", {"parts": {"handle": "front 1, right 1", "roof": "front 2, right 2", "glass": "front 3, right 3", "base": "front 4, right 4"}})
    # The same parts named by cells instead of region numbers: the spec should barely move.
    client.call("reference", {"parts": {"handle": "front C1, right C1", "roof": "front C3, right C3", "glass": "front C5, right C5", "base": "front C8, right C8"}})
    client.call("run", {"script": BLOCKOUT, "compare": True})
    client.call("run", {"script": FIRST_TRY, "compare": True})
    fix = [
        {"find": "box(60, 60, 60).move(0, 0, 40)", "replace": "box(60, 60, 70).move(0, 0, 45)"},
        {"find": "roof.move(0, 0, 70)", "replace": "roof.move(0, 0, 80)"},
        {"find": 'part("base"', "replace": 'const ring = revolve([[8, -2], [12, -2], [12, 2], [8, 2]]).rotate(90, 0, 0).move(0, 0, 118);\npart("handle", ring, { color: "#333333" });\npart("base"'},
    ]
    client.call("run", {"edits": fix, "compare": True})
    client.process.stdin.close()
    print("=== new session: reopen the same art")
    client = Client(executable)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("reference", {"path": art})
    client.call("run", {"script": FIRST_TRY, "compare": True})
    for index, image in enumerate(client.images):
        with open(f"{output_dir}/reference{index}.png", "wb") as file:
            file.write(image)
    client.process.stdin.close()


if __name__ == "__main__":
    main()
