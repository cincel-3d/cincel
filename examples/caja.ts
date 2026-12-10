// Caja con tapa y cuatro agujeros de tornillo: ejemplo mínimo de Cincel.
const wall = 2;
const [width, depth, height] = [60, 40, 20];
const shell = box(width, depth, height).cut(box(width - 2 * wall, depth - 2 * wall, height).move(0, 0, wall));
const screws = [-1, 1].flatMap((sx) => [-1, 1].map((sy) => cylinder(1.5, 10).move(sx * 25, sy * 15, 0)));
part("body", shell.move(0, 0, height / 2), { color: "#4a7" });
part("lid", box(width, depth, 3).cut(screws).move(0, 0, height + 1.5), { color: "#eee" });
expect("lid").touches("body").holes(4);
expect("body").bodies(1);
