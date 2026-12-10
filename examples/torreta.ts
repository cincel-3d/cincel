// Torreta de juego: base giratoria, cuerpo con rejillas, dos cañones y un radar. Prueba de carga media.
const base = cylinder(40, 12).move(0, 0, 6);
const ring = revolve([[30, 12], [36, 12], [34, 16], [30, 16]]);
const vents = Array.from({ length: 12 }, (_, i) => box(3, 30, 8).move(-27.5 + i * 5, -15, 30));
const hull = box(60, 50, 30).move(0, 0, 31).cut(vents);
const barrel = (side: number) =>
  cylinder(4, 70, { axis: "y", name: "barrel" }).cut(cylinder(2.5, 72, { axis: "y", name: "bore" })).move(side * 15, -60, 34);
const radar = fuse(cylinder(1.5, 14).move(20, 15, 53), sphere(6).scale(1, 1, 0.4).move(20, 15, 61));
const bolts = Array.from({ length: 24 }, (_, i) => {
  const angle = (i / 24) * 2 * Math.PI;
  return cylinder(1.2, 14).move(36 * Math.cos(angle), 36 * Math.sin(angle), 6);
});
part("base", base.cut(bolts), { color: "#555" });
part("ring", ring, { color: "#999", metallic: 1, roughness: 0.3 });
part("hull", hull, { color: "#6a5" });
part("barrel_left", barrel(-1), { color: "#333", metallic: 1 });
part("barrel_right", barrel(1), { color: "#333", metallic: 1 });
part("radar", radar, { color: "#ddd" });
expect("hull").touches("ring");
expect("base").holes(24).touches("ring");
expect("barrel_left").touches("hull");
expect("radar").touches("hull").bodies(1);
