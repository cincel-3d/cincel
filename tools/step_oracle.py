"""STEP oracle: reads exported STEP files with OpenCASCADE (OCP) and reports whether a reference
CAD kernel accepts them, their volume, and how many faces kept analytic surfaces.

OpenCASCADE is LGPL; it is used here only as an external test oracle and never linked into Cincel.
Usage: python tools/step_oracle.py <folder-with-step-files> [--json out.json]
"""

import argparse
import json
import sys
from pathlib import Path

from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GeomAbs import GeomAbs_SurfaceType
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_FACE, TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

ANALYTIC_SURFACES = {
    GeomAbs_SurfaceType.GeomAbs_Plane,
    GeomAbs_SurfaceType.GeomAbs_Cylinder,
    GeomAbs_SurfaceType.GeomAbs_Cone,
    GeomAbs_SurfaceType.GeomAbs_Sphere,
    GeomAbs_SurfaceType.GeomAbs_Torus,
}


def count_shapes(shape, kind):
    explorer = TopExp_Explorer(shape, kind)
    count = 0
    while explorer.More():
        count += 1
        explorer.Next()
    return count


def surface_kinds(shape):
    analytic = freeform = 0
    explorer = TopExp_Explorer(shape, TopAbs_FACE)
    while explorer.More():
        surface_type = BRepAdaptor_Surface(TopoDS.Face(explorer.Current())).GetType()
        if surface_type in ANALYTIC_SURFACES:
            analytic += 1
        else:
            freeform += 1
        explorer.Next()
    return analytic, freeform


def inspect_step(path):
    reader = STEPControl_Reader()
    if reader.ReadFile(str(path)) != IFSelect_RetDone:
        return {"file": path.as_posix(), "read": False}
    reader.TransferRoots()
    shape = reader.OneShape()
    properties = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, properties)
    analytic, freeform = surface_kinds(shape)
    return {
        "file": path.as_posix(),
        "read": True,
        "valid": BRepCheck_Analyzer(shape).IsValid(),
        "solids": count_shapes(shape, TopAbs_SOLID),
        "volume": properties.Mass(),
        "analytic_faces": analytic,
        "freeform_faces": freeform,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--json", type=Path)
    arguments = parser.parse_args()
    if not arguments.folder.is_dir():
        sys.exit(f"step_oracle: not a folder: {arguments.folder}")

    results = [inspect_step(path) for path in sorted(arguments.folder.rglob("*.step"))]
    for result in results:
        if not result["read"]:
            print(f"{result['file']:<40} NO SE PUDO LEER")
            continue
        print(
            f"{result['file']:<40} válido {str(result['valid']):<5} sólidos {result['solids']:>2} "
            f"volumen {result['volume']:>14.6f} caras analíticas {result['analytic_faces']:>3} libres {result['freeform_faces']:>3}"
        )
    if arguments.json:
        arguments.json.write_text(json.dumps(results, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
