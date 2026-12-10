"""Drives the MCP server inside fake engine projects: the profile is found from the folder, its
briefing arrives once, runs add the profile's lines, and export follows the profile.

Usage: python tools/profile_smoke.py <path-to-cincel-mcp-exe> <scratch-dir>
"""

import json
import os
import shutil
import struct
import sys

from mcp_smoke import Client

CRATE = """
part("crate", box(600, 600, 600).move(0, 0, 300), { color: "#a0522d" });
part("knob", cylinder(40, 80).move(0, 0, 640), { color: "#888888" });
part("ring", revolve([[80, -10], [120, -10], [120, 10], [80, 10]]).move(400, 0, 100), { color: "#c0c0c0" });
part("ball", sphere(3000).move(0, 0, 4000), { color: "#3070ff" });
"""


def text_of(answer):
    return "\n".join(block.get("text", "[image]") for block in answer["content"])


def glb_json(path):
    with open(path, "rb") as file:
        data = file.read()
    length = struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20:20 + length])


def project(root, name, files):
    folder = os.path.join(root, name)
    shutil.rmtree(folder, ignore_errors=True)
    for relative, text in files.items():
        path = os.path.join(folder, relative)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as file:
            file.write(text)
    return folder


def main():
    executable, scratch = sys.argv[1], sys.argv[2]
    roblox = project(scratch, "rojo-game", {"default.project.json": "{}"})
    client = Client(executable, cwd=roblox)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("run", {"script": CRATE})
    client.call("run", {"edits": [{"find": "sphere(3000)", "replace": "sphere(2900)"}]})
    out = os.path.join(roblox, "crate.glb")
    client.call("export", {"path": out})
    for mesh in glb_json(out)["meshes"]:
        print(f"   mesh {mesh['name']}: {len(mesh['primitives'])} primitives")
    print("   cincel.toml:", open(os.path.join(roblox, "cincel.toml"), encoding="utf-8").read().strip())
    client.call("export", {"path": os.path.join(roblox, "crate.stl")})
    client.call("profile", {"name": "impresion-3d"})
    client.call("profile", {"name": "godot"})
    client.call("export", {"path": os.path.join(roblox, "crate-godot.glb")})
    client.call("profile", {"name": "unreal"})
    client.call("profile", {})


if __name__ == "__main__":
    main()
