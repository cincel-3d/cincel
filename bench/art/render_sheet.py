# Draws a concept-art sheet (front, right and top views, orthographic, flat studio shading with
# ink outlines) of a colored GLB, so prop tasks get art made by a renderer other than Cincel's.
# Usage: blender --background --factory-startup --python render_sheet.py -- <model.glb> <sheet.png> <title>

import math
import sys

import bpy
from mathutils import Euler, Matrix, Vector

PAPER = (0.93, 0.90, 0.85)
INK = (0.12, 0.09, 0.07)
GAP_SHARE = 0.35  # space between views, as a share of the model's largest side
MARGIN_SHARE = 0.45
PIXELS_PER_UNIT_TARGET = 1500  # sheet width in pixels
LABEL_SHARE = 0.07


def import_model(path):
    """The model's parts as separate objects (each gets its own ink outline), world placed."""
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete()
    bpy.ops.import_scene.gltf(filepath=path)
    parts = [item for item in bpy.context.scene.objects if item.type == "MESH"]
    for item in parts:
        item.matrix_world = item.matrix_world.copy()
        item.parent = None
    for item in [item for item in bpy.context.scene.objects if item.type != "MESH"]:
        bpy.data.objects.remove(item)
    return parts


def bounds(items):
    corners = [item.matrix_world @ Vector(corner) for item in items for corner in item.bound_box]
    low = Vector([min(corner[axis] for corner in corners) for axis in range(3)])
    high = Vector([max(corner[axis] for corner in corners) for axis in range(3)])
    return low, high


def placed_copy(parts, rotation, x_left, baseline):
    """Copies of all parts turned together so the wanted side faces the camera (which looks
    along +Y), the group's left edge at `x_left` and its bottom on `baseline`."""
    turn = Euler(rotation).to_matrix().to_4x4()
    copies = []
    for part in parts:
        copy = part.copy()
        bpy.context.scene.collection.objects.link(copy)
        copy.matrix_world = turn @ part.matrix_world
        copies.append(copy)
    bpy.context.view_layer.update()
    low, high = bounds(copies)
    shift = Matrix.Translation(Vector((x_left - low.x, -low.y, baseline - low.z)))
    for copy in copies:
        copy.matrix_world = shift @ copy.matrix_world
    bpy.context.view_layer.update()
    return high.x - low.x, high.z - low.z


def label(text, x, z, size):
    bpy.ops.object.text_add(location=(x, -size * 4, z), rotation=(math.pi / 2, 0, 0))
    item = bpy.context.object
    item.data.body = text
    item.data.size = size
    item.data.align_x = "CENTER"
    material = bpy.data.materials.new("ink")
    material.diffuse_color = (*INK, 1)
    item.data.materials.append(material)


def main():
    model_path, sheet_path, title = sys.argv[sys.argv.index("--") + 1 :]
    parts = import_model(model_path)
    low, high = bounds(parts)
    largest = max(high - low)
    gap = largest * GAP_SHARE
    views = [("FRONT", (0, 0, 0)), ("RIGHT", (0, 0, -math.pi / 2)), ("TOP (back edge up)", (math.pi / 2, 0, 0))]
    x = 0.0
    tallest = 0.0
    centers = []
    for name, rotation in views:
        width, height = placed_copy(parts, rotation, x, 0.0)
        centers.append((name, x + width / 2))
        tallest = max(tallest, height)
        x += width + gap
    for part in parts:
        bpy.data.objects.remove(part)
    width_total = x - gap
    text_size = largest * LABEL_SHARE
    for name, center in centers:
        label(name, center, -text_size * 2.2, text_size)
    label(title, width_total / 2, tallest + text_size * 2, text_size * 1.2)

    margin = largest * MARGIN_SHARE
    span_x = width_total + 2 * margin
    span_z = tallest + 2 * margin + text_size * 5
    scene = bpy.context.scene
    camera = bpy.data.cameras.new("sheet")
    camera.type = "ORTHO"
    camera.ortho_scale = max(span_x, span_z)
    camera_object = bpy.data.objects.new("sheet", camera)
    scene.collection.objects.link(camera_object)
    camera_object.rotation_euler = (math.pi / 2, 0, 0)
    camera_object.location = (width_total / 2, -largest * 10, (tallest - text_size * 3) / 2)
    camera.clip_end = largest * 40
    scene.camera = camera_object
    scene.render.resolution_x = PIXELS_PER_UNIT_TARGET
    scene.render.resolution_y = round(PIXELS_PER_UNIT_TARGET * span_z / span_x)
    camera.sensor_fit = "HORIZONTAL"
    camera.ortho_scale = span_x

    scene.render.engine = "BLENDER_WORKBENCH"
    shading = scene.display.shading
    shading.light = "STUDIO"
    shading.color_type = "MATERIAL"
    shading.show_object_outline = True
    shading.object_outline_color = INK
    shading.show_cavity = True
    shading.cavity_type = "WORLD"
    shading.background_type = "VIEWPORT"
    shading.background_color = PAPER
    scene.render.film_transparent = False
    scene.view_settings.view_transform = "Standard"
    scene.render.filepath = sheet_path
    bpy.ops.render.render(write_still=True)


main()
