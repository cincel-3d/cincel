const holes = [-1, 1].flatMap((sx) => [-1, 1].map((sy) => cylinder(3, 20).move(sx * 32, sy * 17, 0)));
part("plate", box(80, 50, 6).cut(holes).move(0, 0, 3));
