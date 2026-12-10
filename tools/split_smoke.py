"""Drives part splitting by cells over MCP: opens art whose parts share one color (so its painted
regions merge), names the parts by grid cells, then blocks them out from the measured spec and
compares. Prints each reply with its time and size.

Usage: python tools/split_smoke.py <path-to-cincel-mcp-exe> <art.png>
"""

import os
import sys

from mcp_smoke import Client
from reference_smoke import BLOCKOUT


def main():
    executable, art = sys.argv[1], sys.argv[2]
    saved = os.path.splitext(art)[0] + ".cincel.json"
    if os.path.exists(saved):
        os.remove(saved)
    client = Client(executable)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("reference", {"path": art})
    client.call("reference", {"views": ["front", "right", "top"], "known": "front x 80"})
    client.call("reference", {"parts": {
        "handle": "front C1, right C1",
        "roof": "front C3, right C3",
        "glass": "front C5, right C5",
        "base": "front C8, right C8",
    }})
    client.call("run", {"script": BLOCKOUT, "compare": True})


if __name__ == "__main__":
    main()
