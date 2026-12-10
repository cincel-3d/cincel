# Loads every imported GLB in res://models and prints what Godot built from it, as one JSON line.
extends SceneTree

const MODELS := "res://models/"


func _init() -> void:
	var results := []
	for file in DirAccess.get_files_at(MODELS):
		if file.get_extension() == "glb":
			results.append(_inspect(file))
	print("CINCEL_RESULTS " + JSON.stringify(results))
	quit()


func _inspect(file: String) -> Dictionary:
	var scene := load(MODELS + file) as PackedScene
	if scene == null:
		return {"file": file, "loaded": false}
	var root := scene.instantiate()
	var found := {"file": file, "loaded": true, "meshes": 0, "triangles": 0, "bodies": [], "shapes": 0}
	_walk(root, found)
	root.free()
	return found


func _walk(node: Node, found: Dictionary) -> void:
	var instance := node as MeshInstance3D
	if instance != null and instance.mesh != null:
		found.meshes += 1
		for surface in instance.mesh.get_surface_count():
			found.triangles += _triangles(instance.mesh.surface_get_arrays(surface))
	if node is PhysicsBody3D:
		found.bodies.append(node.get_class())
	var collider := node as CollisionShape3D
	if collider != null and collider.shape != null:
		found.shapes += 1
	for child in node.get_children():
		_walk(child, found)


func _triangles(arrays: Array) -> int:
	var indices = arrays[Mesh.ARRAY_INDEX]
	if indices != null and indices.size() > 0:
		return indices.size() / 3
	return arrays[Mesh.ARRAY_VERTEX].size() / 3
