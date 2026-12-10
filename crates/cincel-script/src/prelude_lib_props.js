// Parametric props for scenes and games: an enclosure with its lid, a barrel, a panelled door and
// stairs. Each stands on z = 0, centred on X and Y unless noted, in the session's units.
"use strict";

Object.assign(lib, {
  /** An open box with walls of `wall` and an optional fitted lid; `corner` rounds the vertical edges (exact). */
  enclosure(options = {}) {
    const [width, depth, height] = options.size ?? [80, 60, 40];
    [width, depth, height].forEach((value) => __positive(value, "lib.enclosure size"));
    const wall = __positive(options.wall ?? 2, "lib.enclosure wall");
    const corner = options.corner ?? 0;
    const name = options.name ?? "enclosure";
    const clearance = options.clearance ?? 0.2;
    if (corner >= Math.min(width, depth) / 2) throw new RangeError(`lib.enclosure corner ${corner} must be under half the smaller side`);
    const verticalEdges = (source) =>
      ["front & left", "front & right", "back & left", "back & right"].map((pair) => pair.replace(/(\w+) & (\w+)/, `${source}.$1 & ${source}.$2`)).join(", ");
    const rounded = (shape, source, radius) => (radius > 0 ? shape.fillet(radius, verticalEdges(source)) : shape);
    const body = rounded(box(width, depth, height, { name }), name, corner).shell(wall, { open: `${name}.top` }).move(0, 0, height / 2);
    if (options.lid === false) return { body };
    const lidName = `${name}_lid`;
    const plate = rounded(box(width, depth, wall, { name: lidName }), lidName, corner).move(0, 0, height + wall / 2);
    const lipWidth = width - 2 * (wall + clearance);
    const lipDepth = depth - 2 * (wall + clearance);
    const lipHeight = Math.min(height / 4, 4 * wall);
    const lipName = `${lidName}_lip`;
    const lipCorner = Math.max(0, corner - wall - clearance);
    const lip = rounded(box(lipWidth, lipDepth, lipHeight, { name: lipName }), lipName, lipCorner)
      .shell(wall, { open: `${lipName}.bottom` }).move(0, 0, height - lipHeight / 2);
    return { body, lid: plate.fuse(lip) };
  },

  /** A bulging barrel of `staves` boards held by `hoops`; `radius` is at the ends, `bulge` the extra share at the middle. */
  barrel(options = {}) {
    const height = __positive(options.height ?? 900, "lib.barrel height");
    const radius = __positive(options.radius ?? 280, "lib.barrel radius");
    const bulge = options.bulge ?? 0.15;
    const staves = options.staves ?? 18;
    const hoopCount = options.hoops ?? 4;
    const name = options.name ?? "barrel";
    const radiusAt = (z) => radius * (1 + bulge * (1 - ((2 * z) / height - 1) ** 2));
    const profile = (inset) => {
      const points = [[0, 0]];
      for (let i = 0; i <= 24; i++) points.push([radiusAt((height * i) / 24) - inset, (height * i) / 24]);
      points.push([0, height]);
      return points;
    };
    const band = height * 0.045;
    const places = hoopCount === 2 ? [0.08] : [0.08, 0.28];
    const heights = [...places, ...places.map((t) => 1 - t)].slice(0, hoopCount).map((t) => t * height);
    const slabs = heights.length ? group(heights.map((z) => box(radius * 3, radius * 3, band, { name: `${name}_hoop` }).move(0, 0, z))) : null;
    let body = revolve(profile(0), { name });
    if (staves > 0) {
      // Grooves only as deep as one thin outer layer, so they follow the bulge from end to end, and
      // never under a hoop: there the hoop rests on smooth wood.
      const groove = radius * 0.012;
      const layer = body.cut(revolve(profile(groove), { name: `${name}_core` }));
      const reach = radius * (1 + bulge) * 1.2;
      const wedges = Array.from({ length: staves }, (_, i) =>
        box(radius * 0.012, reach, height * 1.2, { name: `${name}_groove` }).move(0, reach / 2, height / 2).rotate(0, 0, (360 * i) / staves));
      // The spans between hoops, where grooves may run, stopping short of each hoop so no groove
      // end meets a hoop edge (coincident faces would leave slivers).
      const clear = band * 0.3;
      const edges = [-0.1 * height, ...heights.flatMap((z) => [z - band / 2 - clear, z + band / 2 + clear]).sort((a, b) => a - b), 1.1 * height];
      const spans = [];
      for (let i = 0; i < edges.length; i += 2) {
        spans.push(box(radius * 3, radius * 3, edges[i + 1] - edges[i], { name: `${name}_groove` }).move(0, 0, (edges[i] + edges[i + 1]) / 2));
      }
      body = body.cut(layer.intersect(fuse(wedges)).intersect(group(spans)));
    }
    if (!slabs) return { body, hoops: null };
    // Hoops are bands of a slightly larger barrel minus the barrel itself: they lie exactly on its
    // surface, touching without overlapping.
    const swelled = revolve(profile(-radius * 0.025), { name: `${name}_hoop` });
    return { body, hoops: swelled.intersect(slabs).cut(body) };
  },

  /** A door leaf in the XZ plane (thickness along Y) with recessed `panels` and a lever `handle` on the side away from the hinges. */
  door(options = {}) {
    const width = __positive(options.width ?? 900, "lib.door width");
    const height = __positive(options.height ?? 2100, "lib.door height");
    const thickness = __positive(options.thickness ?? 40, "lib.door thickness");
    const panels = options.panels ?? 2;
    const name = options.name ?? "door";
    const hingeSign = options.hinges === "right" ? 1 : -1;
    const margin = width * 0.15;
    const rail = height * 0.08;
    const recess = thickness * 0.15;
    const panelHeight = (height - rail * (panels + 1)) / Math.max(panels, 1);
    const recesses = [];
    for (let i = 0; i < panels; i++) {
      const z = rail + panelHeight / 2 + i * (panelHeight + rail);
      for (const face of [-1, 1]) {
        recesses.push(box(width - 2 * margin, recess * 2, panelHeight, { name: `${name}_panel` }).move(0, face * (thickness / 2), z));
      }
    }
    const handleX = -hingeSign * (width / 2 - width * 0.09);
    const handleZ = options.handleHeight ?? Math.min(1000, height * 0.48);
    const spindleSide = thickness * 0.2;
    const spindleHole = box(spindleSide * 1.1, thickness * 2, spindleSide * 1.1, { name: `${name}_spindle_hole` }).move(handleX, 0, handleZ);
    const leaf = box(width, thickness, height, { name }).move(0, 0, height / 2).cut(recesses, spindleHole);
    // The square spindle runs through the leaf and joins both levers, as in a real latch set.
    const spindle = box(spindleSide, thickness * 2.2, spindleSide, { name: `${name}_spindle` }).move(handleX, 0, handleZ);
    const levers = [-1, 1].map((face) => {
      const rose = cylinder(thickness * 0.6, thickness * 0.4, { axis: "y", name: `${name}_rose` }).move(handleX, face * thickness * 0.7, handleZ);
      const neck = cylinder(thickness * 0.2, thickness * 0.8, { axis: "y", name: `${name}_handle` }).move(handleX, face * thickness * 1.0, handleZ);
      const grip = box(width * 0.14, thickness * 0.3, thickness * 0.35, { name: `${name}_handle` })
        .move(handleX + hingeSign * width * 0.06, face * thickness * 1.3, handleZ);
      return fuse(rose, neck, grip);
    });
    return { leaf, handle: fuse(levers, spindle) };
  },

  /** A straight flight of `steps` climbing along +Y: solid, or open treads on two stringers. */
  stairs(options = {}) {
    const steps = options.steps ?? 10;
    if (!(Number.isInteger(steps) && steps >= 1)) throw new RangeError(`lib.stairs steps is ${steps}; expected a whole number >= 1`);
    const rise = __positive(options.rise ?? 175, "lib.stairs rise");
    const run = __positive(options.run ?? 280, "lib.stairs run");
    const width = __positive(options.width ?? 900, "lib.stairs width");
    const name = options.name ?? "stairs";
    if (!options.open) {
      const blocks = Array.from({ length: steps }, (_, i) =>
        box(width, run, rise * (i + 1), { name }).move(0, run * i + run / 2, (rise * (i + 1)) / 2));
      return fuse(blocks);
    }
    const tread = options.tread ?? rise * 0.25;
    const stringer = options.stringer ?? width * 0.06;
    const treads = Array.from({ length: steps }, (_, i) =>
      box(width - 2 * stringer, run * 1.05, tread, { name: `${name}_tread` }).move(0, run * i + run / 2, rise * (i + 1) - tread / 2));
    // A stringer is a sloped board drawn in the YZ plane, then turned so its thickness runs along X.
    const deep = rise * 1.6;
    const top = [run * steps, rise * steps];
    const outline = [[0, 0], [deep * (run / rise) * 0.5, 0], [top[0], top[1] - deep], [top[0], top[1]], [0, deep * 0.6]];
    const board = extrude(outline, stringer, { name: `${name}_stringer` }).rotate(90, 0, 90);
    const stringers = [-1, 1].map((side) => board.move(side * (width / 2 - stringer / 2), 0, 0));
    return fuse(treads, stringers);
  },
});
Object.freeze(lib);
