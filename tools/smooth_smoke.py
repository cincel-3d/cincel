"""Drives the MCP server through subdivision smoothing: a blocky cage turned smooth, with creases
named by face and kept by angle, and a refused selector that lists the faces.

Usage: python tools/smooth_smoke.py <path-to-cincel-mcp-exe> <output-dir>
"""

import os
import sys

from mcp_smoke import Client

SCRIPT = """
const pebble = box(30, 20, 12, { name: "pebble" }).smooth();
part("pebble", pebble, { color: "#999" });
const soap = box(30, 20, 12, { name: "soap" }).smooth({ sharp: "soap.top" }).move(40, 0, 0);
part("soap", soap, { color: "#e8a" });
const cage = box(14, 14, 40, { name: "body" }).fuse(box(40, 10, 8, { name: "arms" }).move(0, 0, 8));
part("figure", cage.smooth().move(-45, 0, 0), { color: "#6a6" });
const knob = cylinder(10, 8, { name: "knob" }).smooth({ angle: 60 }).move(0, 35, 0);
part("knob", knob, { color: "#46c" });
"""

BAD = """
part("soap", box(10, 10, 10, { name: "soap" }).smooth({ sharp: "lid.top" }));
"""


def main():
    executable, output_dir = sys.argv[1], sys.argv[2]
    os.makedirs(output_dir, exist_ok=True)
    client = Client(executable, cwd=output_dir)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("run", {"script": SCRIPT})
    client.call("look", {"views": ["iso", "front", "top"], "size": 512})
    with open(os.path.join(output_dir, "smooth.png"), "wb") as file:
        file.write(client.images[-1])
    client.call("export", {"path": os.path.join(output_dir, "smooth.step")})
    client.call("run", {"script": BAD})


main()
