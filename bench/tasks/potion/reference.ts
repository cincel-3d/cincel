// Round potion flask with a cork: a level-1 prop drawn from art.
const flask = revolve([[0, 0], [18, 0], [26, 6], [30, 20], [29, 34], [22, 48], [9, 56], [8, 74], [10, 76], [10, 80], [0, 80]]);
part("flask", flask, { color: "#5fb0d8" });
part("cork", cylinder(7, 12).move(0, 0, 86), { color: "#a0703c" });
