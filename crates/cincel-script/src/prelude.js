// Cincel's script API. Every call records one graph node through the host; nothing is computed here.
// Lengths are in the session's units (mm by default). Axes: +X width, +Y depth, +Z height (Z up).
"use strict";

const __spec = JSON.parse(__specJson);

const __callerLine = () => {
  const match = /script\.ts:(\d+)/.exec(new Error().stack || "");
  return match ? Number(match[1]) : 0;
};

const __call = (op, fields) => __host(JSON.stringify({ op, ...fields }), __callerLine());

const __ids = (shapes, where) =>
  shapes.flat(Infinity).map((shape) => {
    if (!(shape instanceof Shape)) throw new TypeError(`${where}: expected a shape, got ${typeof shape}`);
    return shape.id;
  });

const __vector = (value, fallback) => (Array.isArray(value) ? value : fallback);

class Shape {
  constructor(id) {
    this.id = id;
    Object.freeze(this);
  }
  /** Moves by (x, y, z). Primitives start centered on the origin. */
  move(x = 0, y = 0, z = 0) {
    return new Shape(__call("move", { input: this.id, offset: [x, y, z] }));
  }
  /** Rotates in degrees about X, then Y, then Z, around `pivot` (default origin). */
  rotate(x = 0, y = 0, z = 0, pivot = [0, 0, 0]) {
    return new Shape(__call("rotate", { input: this.id, degrees: [x, y, z], pivot }));
  }
  scale(x, y = x, z = x) {
    return new Shape(__call("scale", { input: this.id, factors: [x, y, z] }));
  }
  /** Mirrors across the plane through the origin with normal (x, y, z). */
  mirror(x, y, z) {
    return new Shape(__call("mirror", { input: this.id, normal: [x, y, z] }));
  }
  /** Removes every tool at once (arrays allowed): one batched boolean. */
  cut(...tools) {
    return new Shape(__call("cut", { target: this.id, tools: __ids(tools, "cut") }));
  }
  fuse(...others) {
    return fuse(this, ...others);
  }
  intersect(other) {
    return new Shape(__call("intersect", { first: this.id, second: __ids([other], "intersect")[0] }));
  }
  /** Rounds the edges `edges` names: "lid.top" (around those faces), "lid.top & lid.wall" (where they meet), "*" (all). */
  fillet(radius, edges = "*") {
    return new Shape(__call("fillet", { input: this.id, edges, radius }));
  }
  chamfer(distance, edges = "*") {
    return new Shape(__call("chamfer", { input: this.id, edges, distance }));
  }
  /** Rounds the whole mesh into the smooth surface through its corners (subdivision). Edges `sharp`
   *  names, or folded more than `angle` degrees, stay creased. Mesh only. */
  smooth(options = {}) {
    return new Shape(__call("smooth", { input: this.id, sharp: options.sharp ?? null, angle: options.angle ?? null }));
  }
  /** Hollows to walls of `thickness`; `open` names the faces removed (e.g. "box.top"). */
  shell(thickness, options = {}) {
    const fields = { input: this.id, openings: options.open ?? null, thickness, outward: options.outward ?? false };
    return new Shape(__call("shell", fields));
  }
}

/** An outline as the host wants it: a list of [x, y] points, or { radius, center? } for a circle. */
const __outline = (outline, where) => {
  if (Array.isArray(outline)) return { polygon: outline };
  if (outline && typeof outline.radius === "number") return { radius: outline.radius, center: outline.center ?? null };
  throw new TypeError(`${where}: expected [[x, y], ...] points or { radius }`);
};

/** Carries a profile along a path. The profile is drawn square to the path's start (u across, v up). */
function sweep(profile, path, options = {}) {
  const fields = { outline: __outline(profile, "sweep"), path, name: options.name ?? "sweep" };
  return new Shape(__call("sweep", fields));
}

/** A solid through horizontal sections from bottom to top: { z, ...outline } with points or { radius }. */
function loft(sections, options = {}) {
  const shaped = sections.map((section, index) => {
    const { z, points, ...circle } = section;
    return { z, ...__outline(points ?? circle, `loft section ${index}`) };
  });
  return new Shape(__call("loft", { sections: shaped, smooth: options.smooth ?? false, name: options.name ?? "loft" }));
}

/** Box of width (X), depth (Y), height (Z), centered on the origin. */
function box(width, depth = width, height = width, options = {}) {
  return new Shape(__call("box", { size: [width, depth, height], name: options.name ?? "box" }));
}

/** Cylinder along `axis` ("x" | "y" | "z", default "z"); `top` sets a different top radius (0 = cone). */
function cylinder(radius, height, options = {}) {
  const fields = { radiusBottom: radius, radiusTop: options.top ?? radius, height, axis: options.axis ?? "z" };
  return new Shape(__call("cylinder", { ...fields, name: options.name ?? "cylinder" }));
}

function cone(radiusBottom, radiusTop, height, options = {}) {
  return cylinder(radiusBottom, height, { ...options, top: radiusTop, name: options.name ?? "cone" });
}

function sphere(radius, options = {}) {
  return new Shape(__call("sphere", { radius, name: options.name ?? "sphere" }));
}

/** Extrudes an XY outline ([[x, y], ...], counter-clockwise) up Z by `height`, centered on Z. */
function extrude(outline, height, options = {}) {
  return new Shape(__call("extrude", { outline, holes: options.holes ?? [], height, name: options.name ?? "extrude" }));
}

/** Revolves a profile of [radius, z] points around Z. */
function revolve(profile, options = {}) {
  return new Shape(__call("revolve", { profile, degrees: options.degrees ?? 360, name: options.name ?? "revolve" }));
}

function fuse(...shapes) {
  return new Shape(__call("fuse", { inputs: __ids(shapes, "fuse") }));
}

/** Several bodies in one part that need not touch (balls, rings, a set of bolts): no "do not touch" warning. */
function group(...shapes) {
  return new Shape(__call("group", { inputs: __ids(shapes, "group") }));
}

/** Declares a named output part. color: "#rgb" | "#rrggbb" | "#rrggbbaa". */
function part(name, shape, options = {}) {
  const material = { color: options.color ?? null, metallic: options.metallic ?? null, roughness: options.roughness ?? null };
  __call("part", { name, shape: __ids([shape], "part")[0], ...material });
}

/** Expectations checked after the run; failures come back in the report with their line. */
const __LENGTH_TOLERANCE = 0.01;
const __VOLUME_RELATIVE_TOLERANCE = 0.001;
function expect(name) {
  const check = (kind, values, tolerance, other = null) => {
    __call("check", { part: name, kind, values, other, tolerance });
    return checks;
  };
  const checks = {
    size: (x, y, z, tolerance = __LENGTH_TOLERANCE) => check("size", [x, y, z], tolerance),
    at: (x, y, z, tolerance = __LENGTH_TOLERANCE) => check("center", [x, y, z], tolerance),
    volume: (value, relativeTolerance = __VOLUME_RELATIVE_TOLERANCE) => check("volume", [value], relativeTolerance),
    holes: (count) => check("holes", [count], 0),
    bodies: (count) => check("bodies", [count], 0),
    touches: (other) => check("touches", [], 0, other),
    apart: (other) => check("apart", [], 0, other),
  };
  return checks;
}

function print(...values) {
  __print(values.map((value) => (typeof value === "string" ? value : JSON.stringify(value))).join(" "));
}

/** A part's box measured on the reference art (size, center, min and max as [x, y, z]) and its paint color. */
function spec(name) {
  const found = __spec[name];
  if (!found) {
    const known = Object.keys(__spec);
    const listed = known.length ? known.join(", ") : "none yet (assign parts to art regions with the reference tool)";
    throw new Error(`spec: no part "${name}" in the reference spec; it has ${listed}`);
  }
  // An axis no view shows is null; NaN makes any use of it fail on the line that used it.
  const numbers = (values) => Object.freeze(values.map((value) => (value === null ? NaN : value)));
  // No paint seen: the color stays undefined, so part() falls back to its default.
  const color = found.color ?? undefined;
  return Object.freeze({ size: numbers(found.size), center: numbers(found.center), min: numbers(found.min), max: numbers(found.max), color });
}

// `field` and `lib` load on first use: they are parsed only by the scripts that touch them. The
// getter gives way to the namespace's own global constant once its prelude has run.
for (const name of ["field", "lib"]) {
  Object.defineProperty(globalThis, name, { configurable: true, get: () => __loadLibrary(name) });
}
