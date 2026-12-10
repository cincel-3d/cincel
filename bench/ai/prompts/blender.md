The tool runs Python in Blender. Treat 1 Blender unit as 1 mm and make one object per part, named
after the part. Delete anything in the scene that is not part of the answer (the factory scene
starts with a cube, a camera and a light). Write the answer one file per object with
`os.makedirs("answer", exist_ok=True)` and
`bpy.ops.wm.stl_export(filepath="answer/", use_batch=True, global_scale=1.0)`.
