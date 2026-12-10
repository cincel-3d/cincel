# Exports

Cincel writes GLB for game engines and the web, STL for printing, STEP for CAD programs, and
Minecraft Java models. The `export` tool picks the format from the file extension; the active
profile (`profile` tool) sets units, origin and limits.

## GLB layout

- Y up, meters, as glTF requires; scripts stay Z up in the session's units and Cincel converts.
- One node per part, named after the part, with its material (`flat` paint) or a shared palette
  material (`palette`).
- `art` paint projects the reference art into a texture; `vertex` paint stores it as vertex colors.
- `lods: [0.5, 0.25]` adds simplified levels linked with `MSFT_lod` and `MSFT_screencoverage`.
  Babylon.js and UnityGLTF switch levels; other loaders show the full mesh. The simplifier is
  `cincel-simplify`, a Rust port of meshoptimizer's that gives bit-identical results on every
  platform, WebAssembly included.

## Colliders and bodies

`collision` adds colliders with the `OMI_physics_body` and `OMI_physics_shape` extensions, which
Godot 4 imports natively. The part's node becomes the body; its mesh hangs from a child node, and
each collider shape is another child that holds nothing else, so loaders without the extensions show
the model unchanged.

| `collision` | Shapes | Use |
| --- | --- | --- |
| `pieces` | exact boxes, spheres and cylinders taken from the model, convex hulls for the rest | moving props |
| `hull` | one convex hull per part | cheap moving props |
| `mesh` | the part's own triangles | static scenery only |

The `godot` profile adds `pieces` colliders on static bodies unless the export asks otherwise.
`body` sets how the part moves. Godot 4.7 imports each choice as:

| `body` | Godot node |
| --- | --- |
| `static` (default) | `StaticBody3D` |
| `kinematic` | `AnimatableBody3D` |
| `dynamic` | `RigidBody3D` |

The engine benchmark exports the corpus with every profile and option (80 files), checks each with
the Khronos glTF validator (no errors, no warnings) and imports each in Godot headless, comparing
meshes, triangles, bodies and shapes with what was exported (`bench/results/godot.json`).

## Other engines

Unity 6 (glTFast or UnityGLTF) and Roblox Studio (3D Importer) read the meshes and materials; they
ignore the OMI physics extensions. The `unity` profile adds levels of detail at half and a quarter
of the triangles. The `roblox` profile exports in studs (28 cm), puts the base of the model on the
origin, splits a part over Roblox's 20,000-triangle limit into several primitives (one MeshPart
each), caps textures at 1024 px and suggests a collision fidelity per part, since Roblox reads no
collider from files. Both imports are checked by hand before each release, because neither editor
has a headless importer to automate.
