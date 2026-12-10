"""Drives the Cincel MCP server over stdio like an agent would; prints each reply and its size.

Usage: python tools/mcp_smoke.py <path-to-cincel-mcp-exe> <output-dir>
"""

import base64
import json
import subprocess
import sys
import time

SCRIPT = """
const body = box(60, 40, 20).move(0, 0, 10);
const holes = [-20, 0, 20].map((x) => cylinder(3, 30).move(x, 0, 10));
part("body", body.cut(holes), { color: "#5a7" });
const lid = box(60, 40, 4).move(0, 0, 22);
part("lid", lid, { color: "#ddd" });
"""


class Client:
    def __init__(self, executable, cwd=None):
        self.process = subprocess.Popen(
            [executable], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8", cwd=cwd
        )
        self.next_id = 1
        self.images = []

    def request(self, method, params=None):
        message = {"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params or {}}
        self.next_id += 1
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()
        while True:
            reply = json.loads(self.process.stdout.readline())
            if reply.get("id") == message["id"]:
                return reply

    def notify(self, method):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": method}) + "\n")
        self.process.stdin.flush()

    def call(self, name, arguments):
        started = time.perf_counter()
        reply = self.request("tools/call", {"name": name, "arguments": arguments})
        elapsed = (time.perf_counter() - started) * 1000
        result = reply["result"]
        text = "\n".join(block["text"] for block in result["content"] if block["type"] == "text")
        for block in result["content"]:
            if block["type"] == "image":
                self.images.append(base64.b64decode(block["data"]))
                text += f"\n[image {len(self.images[-1])} bytes]"
        flag = " ERROR" if result.get("isError") else ""
        print(f"--- {name}{flag} ({elapsed:.0f} ms, {len(text)} chars)\n{text}")
        return result


def main():
    executable, output_dir = sys.argv[1], sys.argv[2]
    client = Client(executable)
    init = client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    instructions = init["result"].get("instructions", "")
    client.notify("notifications/initialized")
    tools = client.request("tools/list")["result"]["tools"]
    tool_chars = len(json.dumps(tools))
    print(f"tools: {[tool['name'] for tool in tools]} | definitions {tool_chars} chars | instructions {len(instructions)} chars")
    client.call("run", {"script": SCRIPT})
    client.call("run", {"edits": [{"find": "box(60, 40, 4).move(0, 0, 22)", "replace": "box(60, 40, 4).move(0, 0, 23)"}]})
    client.call("run", {"edits": [{"find": "cylindre", "replace": "x"}]})
    client.call("run", {"edits": [{"find": "cylinder(3, 30)", "replace": "cylindre(3, 30)"}]})
    client.call("measure", {"part": "lid", "other": "body"})
    client.call("history", {"action": "checkpoint", "target": "lid-floating"})
    client.call("history", {"action": "undo"})
    client.call("history", {"action": "list"})
    client.call("look", {})
    client.call("run", {"edits": [{"find": "move(0, 0, 22)", "replace": "move(0, 0, 22.5)"}], "look": {"views": ["front", "iso"], "labels": True}})
    for index, image in enumerate(client.images):
        with open(f"{output_dir}/look{index}.png", "wb") as file:
            file.write(image)
    client.call("export", {"path": f"{output_dir}/smoke.glb"})
    client.call("export", {"path": f"{output_dir}/smoke.stl"})
    client.process.stdin.close()
    client.process.wait(timeout=10)


if __name__ == "__main__":
    main()
