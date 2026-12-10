// Parametric hardware with real dimensions (ISO metric tables), built from the ordinary shape calls.
// Every part stands on z = 0; bolts hang from the underside of their head at z = 0.
"use strict";

/** ISO metric coarse sizes: pitch, hex across flats and head height (ISO 4017), socket head
 *  diameter and height with key size (ISO 4762), countersunk head (ISO 10642), nut height
 *  (ISO 4032) and washer hole, outside diameter and thickness (ISO 7089). */
const __METRIC = Object.freeze({
  M2: { d: 2, pitch: 0.4, flats: 4, head: 1.4, socket: [3.8, 2, 1.5], countersunk: [4.4, 1.2], nut: 1.6, washer: [2.2, 5, 0.3] },
  "M2.5": { d: 2.5, pitch: 0.45, flats: 5, head: 1.7, socket: [4.5, 2.5, 2], countersunk: [5.5, 1.5], nut: 2, washer: [2.7, 6, 0.5] },
  M3: { d: 3, pitch: 0.5, flats: 5.5, head: 2, socket: [5.5, 3, 2.5], countersunk: [6.72, 1.86], nut: 2.4, washer: [3.2, 7, 0.5] },
  M4: { d: 4, pitch: 0.7, flats: 7, head: 2.8, socket: [7, 4, 3], countersunk: [8.96, 2.48], nut: 3.2, washer: [4.3, 9, 0.8] },
  M5: { d: 5, pitch: 0.8, flats: 8, head: 3.5, socket: [8.5, 5, 4], countersunk: [11.2, 3.1], nut: 4.7, washer: [5.3, 10, 1] },
  M6: { d: 6, pitch: 1, flats: 10, head: 4, socket: [10, 6, 5], countersunk: [13.44, 3.72], nut: 5.2, washer: [6.4, 12, 1.6] },
  M8: { d: 8, pitch: 1.25, flats: 13, head: 5.3, socket: [13, 8, 6], countersunk: [17.92, 4.96], nut: 6.8, washer: [8.4, 16, 1.6] },
  M10: { d: 10, pitch: 1.5, flats: 16, head: 6.4, socket: [16, 10, 8], countersunk: [22.4, 6.2], nut: 8.4, washer: [10.5, 20, 2] },
  M12: { d: 12, pitch: 1.75, flats: 18, head: 7.5, socket: [18, 12, 10], countersunk: [26.88, 7.44], nut: 10.8, washer: [13, 24, 2.5] },
  M16: { d: 16, pitch: 2, flats: 24, head: 10, socket: [24, 16, 14], countersunk: [33.6, 8.8], nut: 14.8, washer: [17, 30, 3] },
  M20: { d: 20, pitch: 2.5, flats: 30, head: 12.5, socket: [30, 20, 17], countersunk: [40.32, 10.16], nut: 18, washer: [21, 37, 3] },
  M24: { d: 24, pitch: 3, flats: 36, head: 15, socket: [36, 24, 19], countersunk: [48, 12], nut: 21.5, washer: [25, 44, 4] },
});

/** Deep-groove ball bearings: bore, outside diameter, width (ISO 15). */
const __BEARINGS = Object.freeze({
  "625": [5, 16, 5], "626": [6, 19, 6], "608": [8, 22, 7], "6000": [10, 26, 8], "6001": [12, 28, 8], "6002": [15, 32, 9],
  "6003": [17, 35, 10], "6004": [20, 42, 12], "6005": [25, 47, 12], "6200": [10, 30, 9], "6201": [12, 32, 10],
  "6202": [15, 35, 11], "6203": [17, 40, 12], "6204": [20, 47, 14],
});

const __metric = (size, where) => {
  const found = __METRIC[size];
  if (!found) throw new RangeError(`${where}: no metric size "${size}"; sizes: ${Object.keys(__METRIC).join(", ")}`);
  return found;
};

const __positive = (value, what) => {
  if (!(typeof value === "number" && value > 0 && Number.isFinite(value))) throw new RangeError(`${what} is ${value}; expected a positive number`);
  return value;
};

/** A hexagon across `flats`, corners on ±X. */
const __hexagon = (flats) => {
  const radius = flats / Math.sqrt(3);
  return [0, 1, 2, 3, 4, 5].map((i) => [radius * Math.cos((i * Math.PI) / 3), radius * Math.sin((i * Math.PI) / 3)]);
};

/** A hex prism from z = 0 to `height`, its top (and bottom, if asked) chamfered at 30° like real
 *  heads and nuts: one intersection with a turned profile whose cones start on the flats' circle. */
const __hexPrism = (flats, height, name, bothEnds) => {
  const prism = extrude(__hexagon(flats), height, { name }).move(0, 0, height / 2);
  const corner = (flats / Math.sqrt(3)) * 1.05;
  const rise = (corner - flats / 2) / Math.sqrt(3);
  const bottom = bothEnds ? [[flats / 2, 0], [corner, rise]] : [[corner, 0]];
  const profile = [[0, 0], ...bottom, [corner, height - rise], [flats / 2, height], [0, height]];
  return prism.intersect(revolve(profile, { name: `${name}_chamfer` }));
};

/** ISO thread as a helical ridge on the minor-diameter core, from z = `from` for `length`. */
const __threadedShank = (d, pitch, from, length, name) => {
  const depth = 0.6134 * pitch;
  const core = cylinder(d / 2 - depth, length, { name: `${name}_core` }).move(0, 0, from + length / 2);
  const ridge = [[-0.1 * pitch, -0.44 * pitch], [depth, -pitch / 16], [depth, pitch / 16], [-0.1 * pitch, 0.44 * pitch]];
  const turns = (length - pitch) / pitch;
  const helix = sweep(ridge, { helix: { radius: d / 2 - depth, pitch, turns } }, { name: `${name}_thread` });
  return core.fuse(helix.move(0, 0, from + pitch / 2));
};

const lib = {
  /** A metric bolt: head "hex" | "socket" | "countersunk". `thread: true` models the real ISO helix:
   *  quick as a mesh, but its exact STEP form takes seconds per turn to build. */
  bolt(options = {}) {
    const size = options.size ?? "M6";
    const m = __metric(size, "lib.bolt");
    const length = __positive(options.length ?? 4 * m.d, "lib.bolt length");
    const name = options.name ?? "bolt";
    const head = options.head ?? "hex";
    // A countersunk bolt's length includes its head; the others are measured from under the head.
    const shankStart = -length;
    // The countersunk shank runs up into its cone head, so the two always fuse into one body.
    const shankLength = length;
    const shank = options.thread
      ? __threadedShank(m.d, m.pitch, shankStart, shankLength, name)
      : cylinder(m.d / 2, shankLength, { name: `${name}_shank` }).move(0, 0, shankStart + shankLength / 2);
    if (head === "hex") return __hexPrism(m.flats, m.head, `${name}_head`, false).fuse(shank);
    const socketHole = (top, depth) => extrude(__hexagon(m.socket[2]), depth * 2, { name: `${name}_socket` }).move(0, 0, top);
    if (head === "socket") {
      const [diameter, height] = m.socket;
      const cap = cylinder(diameter / 2, height, { name: `${name}_head` }).move(0, 0, height / 2);
      return cap.fuse(shank).cut(socketHole(height, 0.6 * height));
    }
    if (head === "countersunk") {
      const [diameter, height] = m.countersunk;
      const cap = cylinder(m.d / 2, height, { top: diameter / 2, name: `${name}_head` }).move(0, 0, -height / 2);
      return cap.fuse(shank).cut(socketHole(0, 0.7 * height));
    }
    throw new RangeError(`lib.bolt: head "${head}"; expected "hex", "socket" or "countersunk"`);
  },

  /** A metric hex nut (ISO 4032), chamfered both ends, standing on z = 0. */
  nut(options = {}) {
    const m = __metric(options.size ?? "M6", "lib.nut");
    const name = options.name ?? "nut";
    const hole = cylinder(m.d / 2, m.nut * 3, { name: `${name}_hole` }).move(0, 0, m.nut / 2);
    return __hexPrism(m.flats, m.nut, name, true).cut(hole);
  },

  /** A plain metric washer (ISO 7089) on z = 0. */
  washer(options = {}) {
    const [hole, outside, thickness] = __metric(options.size ?? "M6", "lib.washer").washer;
    const name = options.name ?? "washer";
    const ring = [[hole / 2, 0], [outside / 2, 0], [outside / 2, thickness], [hole / 2, thickness]];
    return revolve(ring, { name });
  },

  /** A deep-groove ball bearing by designation ("608", "6204", ...): rings and balls as separate shapes. */
  bearing(options = {}) {
    const designation = String(options.size ?? "608");
    const dims = __BEARINGS[designation];
    if (!dims) throw new RangeError(`lib.bearing: no bearing "${designation}"; sizes: ${Object.keys(__BEARINGS).join(", ")}`);
    const [bore, outside, width] = dims;
    const name = options.name ?? "bearing";
    const section = (outside - bore) / 2;
    const pitchRadius = (bore + outside) / 4;
    const ball = 0.3 * section;
    const groove = ball * 1.04;
    const ringWall = (section - 2 * ball) / 2 + ball * 0.6;
    const arcPoints = (from, to, radial) => Array.from({ length: 13 }, (_, i) => {
      const angle = from + ((to - from) * i) / 12;
      return [pitchRadius + radial * groove * Math.cos(angle), width / 2 + groove * Math.sin(angle)];
    });
    const outerInside = outside / 2 - ringWall;
    const innerOutside = bore / 2 + ringWall;
    // The groove is the arc of the ball's circle that reaches past each ring's running face.
    const reach = (face) => Math.acos(Math.min(1, Math.abs(face - pitchRadius) / groove));
    const outerProfile = [[outerInside, 0], [outside / 2, 0], [outside / 2, width], [outerInside, width],
      ...arcPoints(reach(outerInside), -reach(outerInside), 1)];
    const innerProfile = [[bore / 2, 0], [innerOutside, 0], ...arcPoints(-reach(innerOutside), reach(innerOutside), -1),
      [innerOutside, width], [bore / 2, width]];
    const count = Math.max(6, Math.floor((2 * Math.PI * pitchRadius) / (2 * ball * 1.25)));
    const balls = Array.from({ length: count }, (_, i) => {
      const angle = (2 * Math.PI * i) / count;
      return sphere(ball, { name: `${name}_ball` }).move(pitchRadius * Math.cos(angle), pitchRadius * Math.sin(angle), width / 2);
    });
    // A thin cage ring through the ball centres holds them, as in a real bearing, making one body.
    const cageSection = [[pitchRadius - ball * 0.2, width / 2 - ball * 0.3], [pitchRadius + ball * 0.2, width / 2 - ball * 0.3],
      [pitchRadius + ball * 0.2, width / 2 + ball * 0.3], [pitchRadius - ball * 0.2, width / 2 + ball * 0.3]];
    const cage = revolve(cageSection, { name: `${name}_cage` });
    return { outer: revolve(outerProfile, { name: `${name}_outer` }), inner: revolve(innerProfile, { name: `${name}_inner` }), balls: fuse(balls, cage) };
  },

  /** An involute spur gear of `teeth` and `module` (pitch diameter = module × teeth), `width` thick, on z = 0. */
  gear(options = {}) {
    const module = __positive(options.module ?? 1, "lib.gear module");
    const teeth = options.teeth ?? 20;
    if (!(Number.isInteger(teeth) && teeth >= 6)) throw new RangeError(`lib.gear teeth is ${teeth}; expected a whole number >= 6`);
    const width = __positive(options.width ?? 5 * module, "lib.gear width");
    const pressure = ((options.pressureAngle ?? 20) * Math.PI) / 180;
    const name = options.name ?? "gear";
    const pitchRadius = (module * teeth) / 2;
    const baseRadius = pitchRadius * Math.cos(pressure);
    const tipRadius = pitchRadius + module;
    const rootRadius = pitchRadius - 1.25 * module;
    const involute = (angle) => Math.tan(angle) - angle;
    // Half the tooth's angular width at radius r: half a pitch-circle tooth, corrected along the involute.
    const halfWidth = (r) => Math.PI / (2 * teeth) + involute(pressure) - involute(Math.acos(Math.min(1, baseRadius / r)));
    const flank = [];
    const start = Math.max(baseRadius, rootRadius);
    for (let i = 0; i <= 10; i++) flank.push(start + ((tipRadius - start) * i) / 10);
    const outline = [];
    for (let tooth = 0; tooth < teeth; tooth++) {
      const center = (2 * Math.PI * tooth) / teeth;
      const polar = (r, angle) => [r * Math.cos(angle), r * Math.sin(angle)];
      if (rootRadius < baseRadius) outline.push(polar(rootRadius, center - halfWidth(baseRadius)));
      for (const r of flank) outline.push(polar(r, center - halfWidth(r)));
      for (const r of [...flank].reverse()) outline.push(polar(r, center + halfWidth(r)));
      if (rootRadius < baseRadius) outline.push(polar(rootRadius, center + halfWidth(baseRadius)));
      const gapEnd = center + (2 * Math.PI) / teeth - halfWidth(start);
      const gapStart = center + halfWidth(start);
      for (let i = 1; i < 4; i++) outline.push(polar(rootRadius, gapStart + ((gapEnd - gapStart) * i) / 4));
    }
    const body = extrude(outline, width, { name }).move(0, 0, width / 2);
    if (!options.bore) return body;
    return body.cut(cylinder(options.bore / 2, width * 3, { name: `${name}_bore` }).move(0, 0, width / 2));
  },

  /** A coil spring of round wire around Z, starting at (radius, 0, 0) on z = 0. */
  spring(options = {}) {
    const radius = __positive(options.radius ?? 5, "lib.spring radius");
    const wire = __positive(options.wire ?? 0.8, "lib.spring wire");
    const pitch = __positive(options.pitch ?? 3 * wire, "lib.spring pitch");
    const turns = __positive(options.turns ?? 8, "lib.spring turns");
    if (pitch <= 2 * wire) throw new RangeError(`lib.spring pitch ${pitch} must exceed the wire diameter ${2 * wire}`);
    return sweep({ radius: wire }, { helix: { radius, pitch, turns } }, { name: options.name ?? "spring" }).move(0, 0, wire);
  },

  /** A butt hinge along X, pin on the X axis: two leaves (open `angle` degrees, 180 = flat) and the pin. */
  hinge(options = {}) {
    const length = __positive(options.length ?? 60, "lib.hinge length");
    const leaf = __positive(options.width ?? 25, "lib.hinge width");
    const thickness = __positive(options.thickness ?? 2, "lib.hinge thickness");
    const knuckles = options.knuckles ?? 5;
    const name = options.name ?? "hinge";
    const angle = options.angle ?? 180;
    const knuckleRadius = thickness * 1.5;
    const pinRadius = thickness * 0.7;
    const gap = Math.max(0.2, thickness * 0.1);
    const segment = (length - gap * (knuckles - 1)) / knuckles;
    const barrel = (i, radius, extra, tag) =>
      cylinder(radius, segment + extra, { axis: "x", name: `${name}_${tag}` }).move(-length / 2 + segment / 2 + i * (segment + gap), 0, 0);
    const pinHole = cylinder(pinRadius + gap / 2, length + 2, { axis: "x", name: `${name}_pin_hole` });
    // Leaf A owns the even knuckles, leaf B the odd ones; each clears the other's with `gap` all round.
    const side = (sign, tag) => {
      const owns = (i) => i % 2 === (sign < 0 ? 0 : 1);
      const knuckleIndices = Array.from({ length: knuckles }, (_, i) => i);
      const plate = box(length, leaf, thickness, { name: `${name}_${tag}` }).move(0, (sign * leaf) / 2, 0);
      const holes = [-0.3, 0, 0.3].map((t) => cylinder(thickness * 0.9, thickness * 3, { name: `${name}_${tag}_hole` }).move(t * length, sign * leaf * 0.6, 0));
      const own = knuckleIndices.filter(owns).map((i) => barrel(i, knuckleRadius, 0, tag));
      const clearance = knuckleIndices.filter((i) => !owns(i)).map((i) => barrel(i, knuckleRadius + gap, 2 * gap, "clearance"));
      return plate.fuse(own).cut(clearance, holes, pinHole);
    };
    return {
      leafA: side(-1, "leaf_a"),
      leafB: side(1, "leaf_b").rotate(180 - angle, 0, 0),
      pin: cylinder(pinRadius, length, { axis: "x", name: `${name}_pin` }),
    };
  },
};
