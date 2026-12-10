"""Downloads the Thingi10K subset the engine benchmark booleans against, as binary STL files.

The subset is every clean solid in the dataset's own metadata (closed, manifold, oriented, one body,
no self-intersections or degenerate faces) with 1,000-40,000 triangles, ordered by a hash of its id
and cut to SUBSET_SIZE, so the same models are chosen on every machine. Models are not
redistributed: each user downloads them from the dataset's host.

Usage: python bench/engine/fetch_thingi10k.py <cache-dir>
"""

import csv
import hashlib
import io
import os
import struct
import sys
import urllib.request

import numpy

DATASET = "https://huggingface.co/datasets/Thingi10K/Thingi10K/resolve/main"
SUBSET_SIZE = 200
FACE_RANGE = (1000, 40000)
CLEAN_FLAGS = {"vertex_manifold": "1", "edge_manifold": "1", "oriented": "1", "solid": "1",
               "num_boundary_edges": "0", "num_self_intersections": "0", "num_connected_components": "1",
               "num_geometrical_degenerated_faces": "0", "num_combinatorial_degenerated_faces": "0",
               "num_duplicated_faces": "0"}


def download(url):
    request = urllib.request.Request(url, headers={"User-Agent": "cincel-bench"})
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.read()


def clean_ids(metadata_csv):
    rows = csv.DictReader(io.StringIO(metadata_csv))
    chosen = [row["file_id"] for row in rows
              if all(row[key] == value for key, value in CLEAN_FLAGS.items())
              and FACE_RANGE[0] <= int(row["num_faces"]) <= FACE_RANGE[1]]
    chosen.sort(key=lambda file_id: hashlib.sha256(file_id.encode()).hexdigest())
    return chosen[:SUBSET_SIZE]


def binary_stl(vertices, facets):
    triangles = vertices[facets]
    normals = numpy.zeros((len(facets), 3), dtype=numpy.float32)
    record = numpy.zeros(len(facets), dtype=[("normal", "<f4", 3), ("corners", "<f4", (3, 3)), ("attribute", "<u2")])
    record["normal"] = normals
    record["corners"] = triangles.astype(numpy.float32)
    return b"\0" * 80 + struct.pack("<I", len(facets)) + record.tobytes()


def main():
    cache = sys.argv[1]
    os.makedirs(cache, exist_ok=True)
    ids = clean_ids(download(f"{DATASET}/metadata/geometry_data.csv").decode())
    for count, file_id in enumerate(ids, 1):
        target = os.path.join(cache, f"{file_id}.stl")
        if os.path.exists(target):
            continue
        archive = numpy.load(io.BytesIO(download(f"{DATASET}/npz/{file_id}.npz")))
        with open(target, "wb") as file:
            file.write(binary_stl(archive["vertices"], archive["facets"]))
        if count % 20 == 0:
            print(f"{count}/{len(ids)}", flush=True)
    print(f"{len(ids)} models in {cache}")


main()
