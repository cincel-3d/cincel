// Short sword standing on its pommel, blade up: a level-2 prop drawn from art.
const blade = loft([
  { z: 0, points: [[-14, 0], [0, -3], [14, 0], [0, 3]] },
  { z: 110, points: [[-11, 0], [0, -2.5], [11, 0], [0, 2.5]] },
  { z: 135, points: [[-0.5, 0], [0, -0.5], [0.5, 0], [0, 0.5]] },
]);
part("pommel", sphere(9).move(0, 0, 9), { color: "#c9a227", metallic: 1 });
part("grip", cylinder(5, 40).move(0, 0, 38), { color: "#4a2c1a" });
part("guard", box(64, 12, 8).move(0, 0, 62), { color: "#c9a227", metallic: 1 });
part("blade", blade.move(0, 0, 66), { color: "#c8d0d8", metallic: 1, roughness: 0.3 });
