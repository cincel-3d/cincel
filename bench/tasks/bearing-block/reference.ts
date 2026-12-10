// Pillow block: a housing with a 608 bearing pressed in and an 8 mm shaft through it.
const housing = box(40, 20, 34).move(0, 0, 17).cut(cylinder(11, 30, { axis: "y" }).move(0, 0, 20));
const bearing = lib.bearing({ size: "608" });
const turn = (shape: Shape) => shape.rotate(90, 0, 0).move(0, 3.5, 20);
part("housing", housing.cut([-16, 16].map((x) => cylinder(2.75, 40).move(x, 0, 0))), { color: "#6a7f99" });
part("bearing_outer", turn(bearing.outer), { color: "#bbbbbb", metallic: 1 });
part("bearing_inner", turn(bearing.inner), { color: "#bbbbbb", metallic: 1 });
part("balls", turn(bearing.balls), { color: "#dddddd", metallic: 1 });
part("shaft", cylinder(4, 60, { axis: "y" }).move(0, 0, 20), { color: "#333333", metallic: 1 });
