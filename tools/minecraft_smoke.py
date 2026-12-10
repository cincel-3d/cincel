"""Drives the MCP server in a fake Fabric mod: the version comes from gradle.properties, runs flag
what a model cannot hold by script line, and export writes Java, Bedrock and Blockbench files.

Usage: python tools/minecraft_smoke.py <path-to-cincel-mcp-exe> <scratch-dir>
"""

import json
import os
import sys

from mcp_smoke import Client
from profile_smoke import project

# Block space: x and y from -8 to 8 across the block, z up from 0 to 16 (pixels).
LANTERN = """
part("base", box(10, 10, 2).move(0, 0, 1), { color: "#3a3a3a" });
const glass = box(8, 8, 7).move(0, 0, 5.5).cut(box(6, 6, 8).move(0, 0, 5.5));
part("cage", glass, { color: "#e8b84a" });
part("roof", box(6, 6, 2).move(0, 0, 10), { color: "#3a3a3a" });
part("hook", cylinder(1, 3).move(0, 0, 12.5), { color: "#5a5a5a" });
part("flag", box(1, 4, 3).rotate(0, 0, 30).move(5, 0, 12), { color: "#c03030" });
"""

FIXES = [
    {"find": 'cylinder(1, 3).move(0, 0, 12.5)', "replace": 'box(2, 2, 3).move(0, 0, 12.5)'},
    {"find": "rotate(0, 0, 30)", "replace": "rotate(0, 0, 22.5)"},
]


def main():
    executable, scratch = sys.argv[1], sys.argv[2]
    mod = project(scratch, "fabric-mod", {
        "src/main/resources/fabric.mod.json": '{"depends": {"minecraft": "~1.21.4"}}',
        "gradle.properties": "minecraft_version=1.21.4\n",
    })
    client = Client(executable, cwd=mod)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("run", {"script": LANTERN})
    client.call("export", {"path": os.path.join(mod, "lantern.json")})
    client.call("run", {"edits": FIXES})
    model = os.path.join(mod, "src", "main", "resources", "assets", "lumen", "models", "block", "lantern.json")
    client.call("export", {"path": model})
    client.call("export", {"path": os.path.join(mod, "src", "main", "resources", "assets", "lumen", "models", "item", "lantern_item.json")})
    client.call("export", {"path": os.path.join(mod, "lantern.geo.json")})
    client.call("export", {"path": os.path.join(mod, "lantern.bbmodel")})
    with open(model, encoding="utf-8") as file:
        document = json.load(file)
    print(json.dumps(document["elements"][-1], indent=1)[:900])
    client.call("profile", {"name": "minecraft-java-26.4"})
    client.call("run", {"edits": [{"find": "rotate(0, 0, 22.5)", "replace": "rotate(10, 0, 30)"}]})
    client.call("export", {"path": os.path.join(mod, "lantern-26.json")})


if __name__ == "__main__":
    main()
