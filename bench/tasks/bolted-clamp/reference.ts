// Clamp bar bolted to a base plate with two M6 hex bolts and nuts.
const clearance = (height: number) => [-40, 40].map((x) => cylinder(3.3, height + 2).move(x, 0, 0));
part("base", box(100, 60, 10).cut(clearance(10)).move(0, 0, 5), { color: "#8899aa" });
part("bar", box(100, 20, 8).cut(clearance(8)).move(0, 0, 14), { color: "#aa8855" });
for (const [index, x] of [-40, 40].entries()) {
  part(`bolt_${index + 1}`, lib.bolt({ size: "M6", length: 25, head: "hex" }).move(x, 0, 18), { color: "#444444", metallic: 1 });
  part(`nut_${index + 1}`, lib.nut({ size: "M6" }).move(x, 0, -5.2), { color: "#555555", metallic: 1 });
}
