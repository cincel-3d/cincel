// Lantern measured from its hand-drawn concept sheet (3 px per mm): base, glass, pyramid roof, ring.
const roofProfile = (along: "x" | "y") => {
  const prism = extrude([[-37.5, 0], [37.5, 0], [0, 25]], 75).rotate(90, 0, 0);
  return along === "x" ? prism : prism.rotate(0, 0, 90);
};
const circle: [number, number][] = Array.from({ length: 32 }, (_, i) => {
  const angle = (i / 32) * 2 * Math.PI;
  return [10 + 2 * Math.cos(angle), 2 * Math.sin(angle)];
});
part("base", box(80, 80, 10).move(0, 0, 5), { color: "#634431" });
part("glass", box(60, 60, 70).move(0, 0, 45), { color: "#f2c75c" });
part("roof", roofProfile("x").intersect(roofProfile("y")).move(0, 0, 80), { color: "#5e4330" });
part("ring", revolve(circle).rotate(90, 0, 0).move(0, 0, 117), { color: "#30231a" });
