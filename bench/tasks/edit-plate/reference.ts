// Final state of the plate after every edit: 80 mm long, three holes, rounded vertical corners.
const corners = "p.left & p.front, p.left & p.back, p.right & p.front, p.right & p.back";
const holes = [-30, 0, 30].map((x) => cylinder(2.5, 20).move(x, 0, 0));
part("plate", box(80, 40, 5, { name: "p" }).fillet(4, corners).cut(holes).move(0, 0, 2.5));
