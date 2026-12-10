// Final state of the open box after every edit: 3 mm walls, 4 mm floor, floor hole, top lip chamfer.
const outside = box(50, 50, 30, { name: "o" }).chamfer(1, "o.top & o.left, o.top & o.right, o.top & o.front, o.top & o.back");
const inside = box(44, 44, 30).move(0, 0, 4 + 15);
part("box", outside.move(0, 0, 15).cut(inside, cylinder(10, 20).move(0, 0, 0)));
