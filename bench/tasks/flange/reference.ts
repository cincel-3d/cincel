const bolts = Array.from({ length: 6 }, (_, i) => {
  const angle = (i / 6) * 2 * Math.PI;
  return cylinder(4.5, 30).move(38 * Math.cos(angle), 38 * Math.sin(angle), 0);
});
const disc = cylinder(50, 12, { name: "disc" }).chamfer(1.5, "disc.top & disc.wall");
part("flange", disc.cut(cylinder(15, 30), bolts).move(0, 0, 6));
