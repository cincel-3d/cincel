const square: [number, number][] = [[-20, -20], [20, -20], [20, 20], [-20, 20]];
part("duct", loft([{ z: 0, points: square }, { z: 50, radius: 15 }]));
