const path = (start: number, end: number) => ({ points: [[0, 0, start], [0, 0, 40], [end, 0, 40]] as [number, number, number][], bend: 25 });
part("elbow", sweep({ radius: 10 }, path(0, 60)).cut(sweep({ radius: 8 }, path(-1, 61))));
