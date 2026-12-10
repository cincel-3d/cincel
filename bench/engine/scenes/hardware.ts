// Library hardware: a bolt, a nut, a bearing and a gear.
part("bolt", lib.bolt({ size: "M8", length: 30 }).move(0, 0, 30), { color: "#aab" });
part("nut", lib.nut({ size: "M8" }).move(25, 0, 0), { color: "#aab" });
const b = lib.bearing({ size: "608" });
part("outer", b.outer.move(50, 0, 0)); part("inner", b.inner.move(50, 0, 0)); part("balls", b.balls.move(50, 0, 0));
part("gear", lib.gear({ module: 1.5, teeth: 24, width: 8, bore: 8 }).move(0, 50, 0), { color: "#c93" });
