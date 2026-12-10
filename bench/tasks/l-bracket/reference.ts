// L profile in the XZ plane (outline y = z), with the inside corner rounded by a 5 mm arc.
const arc = Array.from({ length: 17 }, (_, i) => {
  const angle = Math.PI + (i / 16) * (Math.PI / 2); // from pointing -x to pointing -z, centered at (10, 10)
  return [10 + 5 * Math.cos(angle), 10 + 5 * Math.sin(angle)] as [number, number];
}).reverse();
const outline: [number, number][] = [[0, 0], [60, 0], [60, 5], [10, 5], ...arc.slice(1, -1), [5, 10], [5, 50], [0, 50]];
const bracket = extrude(outline, 40).rotate(90, 0, 0);
const holes = [-10, 10].map((y) => cylinder(3, 20).move(40, y, 0));
const side = cylinder(3, 20, { axis: "x" }).move(2.5, 0, 35);
part("bracket", bracket.cut(holes, side));
