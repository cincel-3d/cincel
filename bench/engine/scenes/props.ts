// Library props: an enclosure with its lid, a barrel with hoops, and stairs.
const crate1 = lib.enclosure({ size: [120, 80, 50], wall: 2.5, corner: 8 });
part("box", crate1.body); part("lid", crate1.lid);
const barrel = lib.barrel({ height: 160, radius: 50 });
part("barrel", barrel.body.move(200, 0, 0)); part("hoops", barrel.hoops.move(200, 0, 0));
part("stairs", lib.stairs({ steps: 6, rise: 17.5, run: 28, width: 90 }).move(0, 150, 0));
