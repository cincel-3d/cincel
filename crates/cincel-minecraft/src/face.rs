//! The six faces of an element, laid out the way Minecraft maps a texture onto them when it
//! derives UVs itself (minecraft.wiki "Model"; Blockbench's auto-UV): where the texture's top-left
//! corner sits and which edges its u and v run along.

use crate::element::Element;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

pub const DIRECTIONS: [Direction; 6] =
    [Direction::Down, Direction::Up, Direction::North, Direction::South, Direction::West, Direction::East];

impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Direction::Down => "down",
            Direction::Up => "up",
            Direction::North => "north",
            Direction::South => "south",
            Direction::West => "west",
            Direction::East => "east",
        }
    }

    pub fn normal(self) -> [f64; 3] {
        match self {
            Direction::Down => [0.0, -1.0, 0.0],
            Direction::Up => [0.0, 1.0, 0.0],
            Direction::North => [0.0, 0.0, -1.0],
            Direction::South => [0.0, 0.0, 1.0],
            Direction::West => [-1.0, 0.0, 0.0],
            Direction::East => [1.0, 0.0, 0.0],
        }
    }
}

/// A face in its element's unturned frame: `corner` is the texture's top-left, `u` and `v` span
/// the face along the texture's width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceFrame {
    pub corner: [f64; 3],
    pub u: [f64; 3],
    pub v: [f64; 3],
}

impl FaceFrame {
    /// The point at fractions (`along_u`, `along_v`) of the face.
    pub fn at(&self, along_u: f64, along_v: f64) -> [f64; 3] {
        [0, 1, 2].map(|axis| self.corner[axis] + along_u * self.u[axis] + along_v * self.v[axis])
    }

    pub fn width(&self) -> f64 {
        length(self.u)
    }

    pub fn height(&self) -> f64 {
        length(self.v)
    }
}

pub fn frame(element: &Element, direction: Direction) -> FaceFrame {
    let ([x0, y0, z0], [x1, y1, z1]) = (element.from, element.to);
    let (dx, dy, dz) = (x1 - x0, y1 - y0, z1 - z0);
    let (corner, u, v) = match direction {
        Direction::North => ([x1, y1, z0], [-dx, 0.0, 0.0], [0.0, -dy, 0.0]),
        Direction::South => ([x0, y1, z1], [dx, 0.0, 0.0], [0.0, -dy, 0.0]),
        Direction::West => ([x0, y1, z0], [0.0, 0.0, dz], [0.0, -dy, 0.0]),
        Direction::East => ([x1, y1, z1], [0.0, 0.0, -dz], [0.0, -dy, 0.0]),
        Direction::Up => ([x0, y1, z0], [dx, 0.0, 0.0], [0.0, 0.0, dz]),
        Direction::Down => ([x0, y0, z1], [dx, 0.0, 0.0], [0.0, 0.0, -dz]),
    };
    FaceFrame { corner, u, v }
}

/// A point of the element's unturned frame where the game draws it.
pub fn placed_point(element: &Element, point: [f64; 3]) -> [f64; 3] {
    let Some(rotation) = element.rotation else { return point };
    let matrix = rotation.matrix();
    let local = [0, 1, 2].map(|axis| point[axis] - rotation.origin[axis]);
    [0, 1, 2].map(|row| (0..3).map(|k| matrix[row][k] * local[k]).sum::<f64>() + rotation.origin[row])
}

/// A direction of the element's unturned frame as the game draws it.
pub fn placed_direction(element: &Element, direction: [f64; 3]) -> [f64; 3] {
    let Some(rotation) = element.rotation else { return direction };
    let matrix = rotation.matrix();
    [0, 1, 2].map(|row| (0..3).map(|k| matrix[row][k] * direction[k]).sum())
}

fn length(vector: [f64; 3]) -> f64 {
    vector.iter().map(|value| value * value).sum::<f64>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_match_minecraft_auto_uv() {
        let element = Element { from: [1.0, 2.0, 3.0], to: [5.0, 9.0, 12.0], rotation: None };
        // Auto UV north is [16 - to.x, 16 - to.y, 16 - from.x, 16 - from.y]: u starts at to.x and runs to -x.
        let north = frame(&element, Direction::North);
        assert_eq!((north.corner, north.at(1.0, 1.0)), ([5.0, 9.0, 3.0], [1.0, 2.0, 3.0]));
        // Down is [from.x, 16 - to.z, to.x, 16 - from.z]: v starts at to.z.
        let down = frame(&element, Direction::Down);
        assert_eq!((down.corner, down.at(1.0, 1.0)), ([1.0, 2.0, 12.0], [5.0, 2.0, 3.0]));
        for direction in DIRECTIONS {
            let face = frame(&element, direction);
            let cross = [
                face.u[1] * face.v[2] - face.u[2] * face.v[1],
                face.u[2] * face.v[0] - face.u[0] * face.v[2],
                face.u[0] * face.v[1] - face.u[1] * face.v[0],
            ];
            let facing: f64 = (0..3).map(|axis| cross[axis] * direction.normal()[axis]).sum();
            assert!(
                facing < 0.0,
                "{direction:?}: u × v points into the element so the texture reads unmirrored from outside"
            );
        }
    }
}
