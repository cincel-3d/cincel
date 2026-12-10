"""Drives the MCP server through the exact (B-rep) operations an agent writes: fillets and chamfers by
face name, a shell, sweeps along a bent path, a smooth curve and a helix, and a loft.

Usage: python tools/exact_smoke.py <path-to-cincel-mcp-exe> <output-dir>
"""

import os
import sys

from mcp_smoke import Client

SCRIPT = """
const shellBox = box(60, 40, 30, { name: "case" }).move(0, 0, 15)
  .fillet(6, "case.front & case.left, case.front & case.right, case.back & case.left, case.back & case.right")
  .shell(2, { open: "case.top" });
part("case", shellBox, { color: "#4a8" });
const lid = box(60, 40, 4, { name: "lid" }).move(0, 0, 34).chamfer(1, "lid.top");
part("lid", lid, { color: "#ddd" });
const pipe = sweep({ radius: 4 }, { points: [[-40, 0, 5], [-80, 0, 5], [-80, 40, 5], [-80, 40, 40]], bend: 10 }, { name: "pipe" });
part("pipe", pipe, { color: "#c84" });
const spring = sweep({ radius: 1.2 }, { helix: { radius: 8, pitch: 5, turns: 6 } }, { name: "spring" }).move(60, 0, 0);
part("spring", spring, { color: "#888" });
const cable = sweep({ radius: 2 }, { points: [[0, -40, 0], [30, -60, 10], [60, -40, 20], [90, -70, 5]], smooth: true }, { name: "cable" });
part("cable", cable, { color: "#222" });
const outer = loft([{ z: 0, radius: 12 }, { z: 20, radius: 20 }, { z: 45, radius: 8 }, { z: 55, radius: 11 }], { smooth: true, name: "vase" });
const inner = loft([{ z: 2, radius: 10.5 }, { z: 20, radius: 18.5 }, { z: 45, radius: 6.5 }, { z: 56, radius: 9.5 }], { smooth: true, name: "inside" });
part("vase", outer.cut(inner).move(0, 70, 0), { color: "#36c" });
part("cup", cylinder(10, 25, { name: "cup" }).move(-40, 70, 12.5).shell(1.5, { open: "cup.top" }).fillet(0.5, "cup.top"), { color: "#a6c" });
expect("case").bodies(1);
"""

BAD = """
part("case", box(20, 20, 20, { name: "case" }).fillet(2, "lid.top"));
"""

MESH_ONLY = """
part("ring", box(20, 20, 20).cut(sphere(12)));
part("blob", sphere(5).move(30, 0, 0));
"""

NURBS_SHELL = """
part("vase", loft([{ z: 0, radius: 12 }, { z: 30, radius: 20 }, { z: 50, radius: 9 }], { smooth: true, name: "vase" }).shell(1.5, { open: "vase.top" }));
"""


def main():
    executable, output_dir = sys.argv[1], sys.argv[2]
    os.makedirs(output_dir, exist_ok=True)
    client = Client(executable, cwd=output_dir)
    client.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}})
    client.notify("notifications/initialized")
    client.call("run", {"script": SCRIPT})
    client.call("run", {"script": SCRIPT})
    client.call("look", {"views": ["iso", "front", "top"], "size": 512})
    with open(os.path.join(output_dir, "exact.png"), "wb") as file:
        file.write(client.images[-1])
    client.call("export", {"path": os.path.join(output_dir, "exact.glb")})
    step_path = os.path.join(output_dir, "exact.step")
    client.call("export", {"path": step_path})
    client.call("run", {"script": SCRIPT.replace('part("vase"', '// part("vase"')})
    client.call("export", {"path": step_path})
    with open(step_path, encoding="utf-8") as file:
        text = file.read()
    kinds = ["MANIFOLD_SOLID_BREP", "CYLINDRICAL_SURFACE", "TOROIDAL_SURFACE", "B_SPLINE_SURFACE", "PRODUCT("]
    print("step:", {kind: text.count(kind) for kind in kinds})
    client.call("run", {"script": MESH_ONLY})
    client.call("export", {"path": step_path})
    client.call("run", {"script": BAD})
    client.call("run", {"script": NURBS_SHELL})


main()
