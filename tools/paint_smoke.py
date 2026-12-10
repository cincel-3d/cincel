"""Paints the lantern from its reference art four ways and pulls each GLB's texture out for a look.

Usage: python tools/paint_smoke.py <path-to-cincel-mcp-exe> <art.png> <output-dir>
"""

import json
import os
import struct
import sys

from mcp_smoke import Client

LANTERN = """
const tri = extrude([[-38, 0], [38, 0], [0, 25]], 76).rotate(90, 0, 0);
const roof = tri.intersect(tri.rotate(0, 0, 90));
const ring = revolve([[8, -2], [12, -2], [12, 2], [8, 2]]).rotate(90, 0, 0).move(0, 0, 117);
for (const name of ["base", "glass"]) {
  const target = spec(name);
  part(name, box(...target.size).move(...target.center), { color: target.color });
}
part("roof", roof.move(0, 0, 79.5), { color: spec("roof").color });
part("handle", ring, { color: spec("handle").color });
"""


def glb_images(path):
    """Yields the PNG bytes of every image embedded in a GLB."""
    with open(path, "rb") as file:
        data = file.read()
    json_length = struct.unpack_from("<I", data, 12)[0]
    document = json.loads(data[20:20 + json_length])
    binary = data[20 + json_length + 8:]
    for image in document.get("images", []):
        view = document["bufferViews"][image["bufferView"]]
        start = view.get("byteOffset", 0)
        yield binary[start:start + view["byteLength"]]


def main():
    executable, art, output_dir = sys.argv[1], sys.argv[2], sys.argv[3]
    os.makedirs(output_dir, exist_ok=True)
    client = Client(executable)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("reference", {"path": art})
    client.call("reference", {"views": ["front", "right", "top"], "known": "front x 80"})
    client.call("reference", {"parts": {"handle": "front C1, right C1", "roof": "front C3, right C3", "glass": "front C5, right C5", "base": "front C8, right C8"}})
    client.call("run", {"script": LANTERN, "compare": True})
    for paint in ["flat", "palette", "art", "vertex"]:
        path = os.path.join(output_dir, f"lantern-{paint}.glb")
        client.call("export", {"path": path, "paint": paint})
        for index, png in enumerate(glb_images(path)):
            with open(os.path.join(output_dir, f"lantern-{paint}-texture{index}.png"), "wb") as file:
                file.write(png)
    client.call("export", {"path": os.path.join(output_dir, "lantern-lods.glb"), "paint": "art", "lods": [0.5, 0.25]})
    client.call("export", {"path": os.path.join(output_dir, "lantern-bad.glb"), "lods": [0.5, 0.7]})
    client.process.stdin.close()


if __name__ == "__main__":
    main()
