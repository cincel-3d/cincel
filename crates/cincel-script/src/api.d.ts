// Cincel script API. Units: mm. Axes: +X width, +Y depth, +Z up. Primitives are centered on the origin.
interface Shape {
  move(x?: number, y?: number, z?: number): Shape;
  rotate(xDeg?: number, yDeg?: number, zDeg?: number, pivot?: [number, number, number]): Shape; // X, then Y, then Z
  scale(x: number, y?: number, z?: number): Shape;
  mirror(nx: number, ny: number, nz: number): Shape; // plane through origin
  cut(...tools: (Shape | Shape[])[]): Shape; // all tools in one batched boolean
  fuse(...others: (Shape | Shape[])[]): Shape;
  intersect(other: Shape): Shape;
  // Exact finishing (B-rep). edges: "lid.top" = edges around those faces, "lid.top & lid.wall" = where they meet,
  // "lid" = all of lid's faces, "*" = all; join with ",". New faces: "lid.fillet", "lid.chamfer", "<face>_inner".
  fillet(radius: number, edges?: string): Shape;
  chamfer(distance: number, edges?: string): Shape;
  shell(thickness: number, o?: { open?: string; outward?: boolean }): Shape; // open: faces removed, e.g. "box.top"
  // Subdivision: a blocky cage becomes a smooth body; sharp (edge selector) / angle (degrees) keep creases. Mesh only.
  smooth(o?: { sharp?: string; angle?: number }): Shape;
}
type Named = { name?: string }; // face labels become `name.top`, `name.wall`…
declare function box(width: number, depth?: number, height?: number, o?: Named): Shape;
declare function cylinder(radius: number, height: number, o?: Named & { top?: number; axis?: "x" | "y" | "z" }): Shape;
declare function cone(radiusBottom: number, radiusTop: number, height: number, o?: Named): Shape;
declare function sphere(radius: number, o?: Named): Shape;
declare function extrude(outline: [number, number][], height: number, o?: Named & { holes?: [number, number][][] }): Shape; // XY outline (CCW) kept as given; z spans -h/2..h/2 like every primitive
declare function revolve(profile: [number, number][], o?: Named & { degrees?: number }): Shape; // [radius, z] around Z
type Outline = [number, number][] | { radius: number; center?: [number, number] };
type Path = { points: Vec3[]; bend?: number; smooth?: boolean } // bend: corner arc radius; smooth: one curve through all points
  | { helix: { radius: number; pitch: number; turns: number } }; // about Z from (radius, 0, 0)
declare function sweep(profile: Outline, path: Path, o?: Named): Shape; // profile square to the path start: [across, up]; helix: [radial, along axis]
declare function loft(sections: ({ z: number; points: [number, number][] } | { z: number; radius: number; center?: [number, number] })[], o?: Named & { smooth?: boolean }): Shape; // faces bottom, top, side
declare function fuse(...shapes: (Shape | Shape[])[]): Shape;
declare function group(...shapes: (Shape | Shape[])[]): Shape; // separate bodies in one part, no "do not touch" warning
declare function part(name: string, shape: Shape, o?: { color?: string; metallic?: number; roughness?: number }): void; // color "#rrggbb"
interface Expect { // checked after the run; only failures are reported, with their line
  size(x: number, y: number, z: number, tol?: number): Expect; // bbox size, tol default 0.01
  at(x: number, y: number, z: number, tol?: number): Expect; // bbox center
  volume(v: number, relTol?: number): Expect;
  holes(n: number): Expect; bodies(n: number): Expect;
  touches(otherPart: string): Expect; apart(otherPart: string): Expect; // apart = no overlap
}
declare function expect(part: string): Expect;
declare function print(...values: unknown[]): void;
type Vec3 = [number, number, number];
declare function spec(part: string): { size: Vec3; center: Vec3; min: Vec3; max: Vec3; color?: string }; // box and "#rrggbb" paint measured on the reference art (needs reference parts); NaN where no view shows an axis
// Organic shapes: implicit fields (signed distances), blended smoothly, meshed by .solid().
interface Field {
  blend(other: Field, smooth?: number): Field; // smooth: melt radius where they meet
  carve(other: Field, smooth?: number): Field;
  intersect(other: Field, smooth?: number): Field;
  move(x?: number, y?: number, z?: number): Field;
  rotate(x?: number, y?: number, z?: number): Field;
  scale(factor: number): Field;
  symmetric(axis?: "x" | "y" | "z"): Field; // mirror +axis half onto -axis
  round(radius: number): Field;
  shell(thickness: number): Field; // closed hollow wall inside the surface
  noise(amplitude: number, size: number, seed?: number): Field;
  solid(o?: Named & { cell?: number }): Shape; // face "<name>.surface"; cell: grid step (default size/100); mesh only, no STEP
}
declare const field: {
  sphere(radius: number): Field;
  box(x: number, y?: number, z?: number, o?: { round?: number }): Field;
  ellipsoid(x: number, y: number, z: number): Field;
  cylinder(radius: number, height: number, o?: { round?: number }): Field; // along Z
  cone(radiusBottom: number, radiusTop: number, height: number): Field;
  torus(major: number, minor: number): Field; // around Z
  capsule(from: Vec3, to: Vec3, radius: number): Field;
};
// Parametric parts library: real dimensions, standing on z = 0, centred on X and Y. Sizes in mm.
type MetricSize = "M2" | "M2.5" | "M3" | "M4" | "M5" | "M6" | "M8" | "M10" | "M12" | "M16" | "M20" | "M24";
declare const lib: {
  bolt(o?: Named & { size?: MetricSize; length?: number; head?: "hex" | "socket" | "countersunk"; thread?: boolean }): Shape; // ISO 4017/4762/10642; head on z=0, shank down to -length (countersunk: length includes head); thread: real helix, slow in STEP
  nut(o?: Named & { size?: MetricSize }): Shape; // ISO 4032, chamfered both ends
  washer(o?: Named & { size?: MetricSize }): Shape; // ISO 7089
  bearing(o?: Named & { size?: "625" | "626" | "608" | "6000" | "6001" | "6002" | "6003" | "6004" | "6005" | "6200" | "6201" | "6202" | "6203" | "6204" }): { outer: Shape; inner: Shape; balls: Shape }; // balls held by a cage
  gear(o?: Named & { module?: number; teeth?: number; width?: number; bore?: number; pressureAngle?: number }): Shape; // involute spur; pitch diameter = module*teeth
  spring(o?: Named & { radius?: number; wire?: number; pitch?: number; turns?: number }): Shape; // coil about Z, wire radius
  hinge(o?: Named & { length?: number; width?: number; thickness?: number; knuckles?: number; angle?: number }): { leafA: Shape; leafB: Shape; pin: Shape }; // pin on X axis; angle 180 = flat
  enclosure(o?: Named & { size?: [number, number, number]; wall?: number; corner?: number; clearance?: number; lid?: boolean }): { body: Shape; lid?: Shape }; // open box; lid sits on top with an inner lip
  barrel(o?: Named & { height?: number; radius?: number; bulge?: number; staves?: number; hoops?: number }): { body: Shape; hoops: Shape | null }; // hoops: 0, 2 or 4
  door(o?: Named & { width?: number; height?: number; thickness?: number; panels?: number; hinges?: "left" | "right"; handleHeight?: number }): { leaf: Shape; handle: Shape }; // leaf in XZ, thickness along Y
  stairs(o?: Named & { steps?: number; rise?: number; run?: number; width?: number; open?: boolean; tread?: number; stringer?: number }): Shape; // climbs along +Y
};
