const vertical = "b.left & b.front, b.left & b.back, b.right & b.front, b.right & b.back";
part("box", box(70, 50, 30, { name: "b" }).fillet(6, vertical).shell(2, { open: "b.top" }).move(0, 0, 15));
