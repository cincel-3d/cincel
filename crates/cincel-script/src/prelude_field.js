// Implicit fields for organic shapes: describe with distances, blend smoothly, then .solid() meshes it.
// Builds a plain tree here; the host checks it and meshes it once per distinct tree.
"use strict";

class Field {
  constructor(tree) {
    this.tree = tree;
    Object.freeze(this);
  }
  /** Joins two fields; `smooth` (a length) melts them together where they meet. */
  blend(other, smooth = 0) {
    return new Field({ kind: "union", first: this.tree, second: __tree(other, "blend"), smooth });
  }
  /** Removes `other`, with a fillet of size `smooth` along the cut. */
  carve(other, smooth = 0) {
    return new Field({ kind: "carve", target: this.tree, tool: __tree(other, "carve"), smooth });
  }
  intersect(other, smooth = 0) {
    return new Field({ kind: "intersect", first: this.tree, second: __tree(other, "intersect"), smooth });
  }
  move(x = 0, y = 0, z = 0) {
    return new Field({ kind: "move", input: this.tree, offset: [x, y, z] });
  }
  /** Degrees about X, then Y, then Z, around the origin. */
  rotate(x = 0, y = 0, z = 0) {
    return new Field({ kind: "rotate", input: this.tree, degrees: [x, y, z] });
  }
  scale(factor) {
    return new Field({ kind: "scale", input: this.tree, factor });
  }
  /** Mirrors the positive side of `axis` onto the negative side: model one half, get both. */
  symmetric(axis = "x") {
    return new Field({ kind: "symmetric", input: this.tree, axis });
  }
  /** Grows the surface by `radius`, rounding every edge. */
  round(radius) {
    return new Field({ kind: "round", input: this.tree, radius });
  }
  /** Keeps a wall of `thickness` inside the surface (hollow, closed). */
  shell(thickness) {
    return new Field({ kind: "shell", input: this.tree, thickness });
  }
  /** Bumps the surface by up to `amplitude`, with features about `size` apart. */
  noise(amplitude, size, seed = 0) {
    return new Field({ kind: "noise", input: this.tree, amplitude, size, seed });
  }
  /** Meshes the field into a shape whose face is "<name>.surface". */
  solid(options = {}) {
    return new Shape(__call("field", { field: this.tree, name: options.name ?? "field", cell: options.cell ?? null }));
  }
}

const __tree = (value, where) => {
  if (!(value instanceof Field)) throw new TypeError(`${where}: expected a field (field.sphere(...) etc.), got ${typeof value}`);
  return value.tree;
};

/** Primitives centred on the origin; round ones stand along Z. */
const field = Object.freeze({
  sphere: (radius) => new Field({ kind: "sphere", radius }),
  box: (x, y = x, z = x, options = {}) => new Field({ kind: "box", size: [x, y, z], round: options.round ?? 0 }),
  ellipsoid: (x, y, z) => new Field({ kind: "ellipsoid", radii: [x, y, z] }),
  cylinder: (radius, height, options = {}) => new Field({ kind: "cylinder", radius, height, round: options.round ?? 0 }),
  cone: (radiusBottom, radiusTop, height) => new Field({ kind: "cone", radiusBottom, radiusTop, height }),
  torus: (major, minor) => new Field({ kind: "torus", major, minor }),
  capsule: (from, to, radius) => new Field({ kind: "capsule", from, to, radius }),
});
