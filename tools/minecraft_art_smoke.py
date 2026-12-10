"""Paints a box-only lantern from its reference art as a Minecraft block model, for a visual check.

Usage: python tools/minecraft_art_smoke.py <path-to-cincel-mcp-exe> <art.png> <output-dir>
"""

import os
import shutil
import sys

from mcp_smoke import Client
from profile_smoke import project

# The roof steps up in three boxes and the handle is a box with a box cut out: shapes a block holds.
LANTERN = """
for (const name of ["base", "glass"]) {
  const target = spec(name);
  part(name, box(...target.size).move(...target.center), { color: target.color });
}
const roof = spec("roof");
const [w, d, h] = roof.size;
const steps = [0, 1, 2].map(i => box(w * (3 - i) / 3, d * (3 - i) / 3, h / 3).move(roof.center[0], roof.center[1], roof.center[2] - h / 2 + h * (i + 0.5) / 3));
part("roof", steps[0].fuse(steps[1], steps[2]), { color: roof.color });
const handle = spec("handle");
const [hw, hd, hh] = handle.size;
part("handle", box(hw, hd, hh).cut(box(hw - 2, hd + 2, hh - 2)).move(...handle.center), { color: handle.color });
"""


def main():
    executable, art, output_dir = sys.argv[1], sys.argv[2], sys.argv[3]
    # A copy, because calibrating saves the spec next to the art and the example must stay at 80 mm.
    art = shutil.copy(art, os.path.join(output_dir, "lantern-art-reference.png"))
    mod = project(output_dir, "lantern-mod", {"gradle.properties": "minecraft_version=26.4\n", "src/main/resources/fabric.mod.json": "{}"})
    client = Client(executable, cwd=mod)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("reference", {"path": art})
    client.call("reference", {"views": ["front", "right", "top"], "known": "front x 12"})
    client.call("reference", {"parts": {"handle": "front C1, right C1", "roof": "front C3, right C3", "glass": "front C5, right C5", "base": "front C8, right C8"}})
    client.call("run", {"script": LANTERN})
    client.call("export", {"path": os.path.join(output_dir, "lantern-art.json"), "paint": "art"})
    client.call("export", {"path": os.path.join(output_dir, "lantern-flat.json")})


if __name__ == "__main__":
    main()
