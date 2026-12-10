// Treasure chest with a rounded lid, two iron bands and a lock: a level-2 prop drawn from art.
const lidShape = (radius: number, length: number) =>
  cylinder(radius, length, { axis: "x" }).cut(box(length + 2, 2 * radius + 2, radius + 1).move(0, 0, -(radius + 1) / 2)).move(0, 0, 30);
part("body", box(60, 40, 30).move(0, 0, 15), { color: "#8b5a2b" });
part("lid", lidShape(20, 60), { color: "#9c6a35" });
const bands = [-20, 20].flatMap((x) => [box(4, 41, 30.5).move(x, 0, 15.25), lidShape(20.5, 4).move(x, 0, 0)]);
part("bands", fuse(bands), { color: "#6e6e6e", metallic: 1 });
part("lock", box(8, 2, 12).move(0, -21, 30), { color: "#d4af37", metallic: 1 });
