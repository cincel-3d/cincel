"""Draws a test concept-art sheet (front, side and top views of a lantern) with shading, outlines,
a handle loop and a title, on a warm paper background. Used to test the reference workflow.

Usage: python tools/make_lantern_sheet.py <output.png>
Sizes in mm: base 80 x 80 x 10, glass body 60 x 60 x 70, roof to z 105, handle ring to z 130.
"""

import sys
from PIL import Image, ImageDraw

SCALE = 3.0  # pixels per mm on the sheet
PAPER = (236, 230, 216)
INK = (52, 40, 32)


def shaded_rect(draw, box, light, dark):
    left, top, right, bottom = box
    steps = int(right - left)
    for step in range(steps):
        t = step / max(steps - 1, 1)
        color = tuple(int(light[i] * (1 - t) + dark[i] * t) for i in range(3))
        draw.line([(left + step, top), (left + step, bottom)], fill=color)
    draw.rectangle(box, outline=INK, width=3)


def lantern_profile(draw, origin, ring_facing):
    """Front or side elevation; origin is the bottom-center of the object in sheet pixels. The ring
    handle lies in the XZ plane: a full ring from the front, a thin bar from the side."""
    ox, oy = origin
    px = lambda x: ox + x * SCALE
    pz = lambda z: oy - z * SCALE
    shaded_rect(draw, (px(-40), pz(10), px(40), pz(0)), (120, 84, 60), (80, 54, 40))
    shaded_rect(draw, (px(-30), pz(80), px(30), pz(10)), (250, 214, 120), (214, 160, 70))
    draw.polygon([(px(-38), pz(80)), (px(38), pz(80)), (px(0), pz(105))], fill=(96, 70, 52), outline=INK)
    if ring_facing:
        draw.ellipse((px(-12), pz(130), px(12), pz(106)), outline=INK, width=int(4 * SCALE))
    else:
        draw.rectangle((px(-2), pz(130), px(2), pz(106)), fill=INK)


def top_view(draw, origin):
    ox, oy = origin
    p = lambda x, y: (ox + x * SCALE, oy - y * SCALE)
    shaded_rect(draw, (*p(-40, 40), *p(40, -40)), (120, 84, 60), (80, 54, 40))
    # The pyramid roof from above: four faces lit differently, hip lines inked corner to apex.
    corners = [p(-38, -38), p(38, -38), p(38, 38), p(-38, 38)]
    face_colors = [(98, 70, 52), (110, 80, 60), (122, 90, 68), (104, 75, 56)]
    for index, color in enumerate(face_colors):
        draw.polygon([corners[index], corners[(index + 1) % 4], p(0, 0)], fill=color)
    for corner in corners:
        draw.line([corner, p(0, 0)], fill=INK, width=2)
    draw.polygon(corners, outline=INK)
    draw.ellipse((*p(-12, 2), *p(12, -2)), fill=(70, 70, 70), outline=INK)


def main():
    sheet = Image.new("RGB", (1100, 700), PAPER)
    draw = ImageDraw.Draw(sheet)
    lantern_profile(draw, (220, 560), ring_facing=True)
    lantern_profile(draw, (600, 560), ring_facing=False)
    top_view(draw, (920, 330))
    draw.text((30, 20), "LANTERN - concept sheet v1", fill=INK)
    sheet.save(sys.argv[1])


main()
