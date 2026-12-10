"""Draws a hard test sheet for splitting art into parts: the lantern of make_lantern_sheet.py with
every part painted the same flat gray and the lines between parts drawn with gaps, so painted
regions merge and only the lines (and the agent's cells) can tell the parts apart.

Usage: python tools/make_gapped_sheet.py <output.png>
Sizes in mm as in make_lantern_sheet.py: base 80 x 80 x 10, glass 60 x 60 x 70, roof to z 105.
"""

import sys
from PIL import Image, ImageDraw

SCALE = 3.0  # pixels per mm on the sheet
PAPER = (255, 255, 255)
PAINT = (165, 165, 165)
INK = (40, 40, 40)
LINE_WIDTH = 3
GAP_MM = 5.0  # the missing stretch in each line between two parts


def gapped_line(draw, start, end, gap_at):
    """A straight ink line from start to end with a GAP_MM hole starting at fraction gap_at."""
    (x0, y0), (x1, y1) = start, end
    length = ((x1 - x0) ** 2 + (y1 - y0) ** 2) ** 0.5
    gap = GAP_MM * SCALE / length
    point = lambda t: (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
    draw.line([start, point(gap_at)], fill=INK, width=LINE_WIDTH)
    draw.line([point(gap_at + gap), end], fill=INK, width=LINE_WIDTH)


def profile(draw, origin, ring_facing):
    ox, oy = origin
    px = lambda x: ox + x * SCALE
    pz = lambda z: oy - z * SCALE
    draw.rectangle((px(-40), pz(10), px(40), pz(0)), fill=PAINT)
    draw.rectangle((px(-30), pz(80), px(30), pz(10)), fill=PAINT)
    draw.polygon([(px(-38), pz(80)), (px(38), pz(80)), (px(0), pz(105))], fill=PAINT)
    # Outer contour, unbroken.
    contour = [(px(-40), pz(0)), (px(40), pz(0)), (px(40), pz(10)), (px(30), pz(10)), (px(30), pz(80)),
               (px(38), pz(80)), (px(0), pz(105)), (px(-38), pz(80)), (px(-30), pz(80)), (px(-30), pz(10)),
               (px(-40), pz(10))]
    draw.line(contour + [contour[0]], fill=INK, width=LINE_WIDTH)
    # Lines between parts, each with a gap.
    gapped_line(draw, (px(-30), pz(10)), (px(30), pz(10)), 0.6)
    gapped_line(draw, (px(-30), pz(80)), (px(30), pz(80)), 0.2)
    if ring_facing:
        draw.ellipse((px(-12), pz(130), px(12), pz(106)), outline=INK, width=int(4 * SCALE))
    else:
        draw.rectangle((px(-2), pz(130), px(2), pz(106)), fill=INK)


def top_view(draw, origin):
    ox, oy = origin
    p = lambda x, y: (ox + x * SCALE, oy - y * SCALE)
    draw.rectangle((*p(-40, 40), *p(40, -40)), fill=PAINT, outline=INK, width=LINE_WIDTH)
    corners = [p(-38, -38), p(38, -38), p(38, 38), p(-38, 38)]
    for index, corner in enumerate(corners):
        gapped_line(draw, corner, corners[(index + 1) % 4], 0.4)
        draw.line([corner, p(0, 0)], fill=INK, width=2)
    draw.ellipse((*p(-12, 2), *p(12, -2)), fill=INK)


def main():
    sheet = Image.new("RGB", (1100, 700), PAPER)
    draw = ImageDraw.Draw(sheet)
    profile(draw, (220, 560), ring_facing=True)
    profile(draw, (600, 560), ring_facing=False)
    top_view(draw, (920, 330))
    sheet.save(sys.argv[1])


main()
