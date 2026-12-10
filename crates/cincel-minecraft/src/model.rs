//! A whole Minecraft model: every part's elements with their visible faces and one texture. Faces
//! buried inside another element are dropped; the texture is either one swatch per part color or,
//! with a painter, every face at one texel per model pixel, painted from the reference art.

use crate::atlas::pack;
use crate::element::{Element, to_block_space};
use crate::face::{DIRECTIONS, Direction, FaceFrame, frame, placed_direction, placed_point};

/// Texels per side of a part-color swatch; faces sample its middle so filtering never bleeds.
const SWATCH: u32 = 4;
/// Largest face, in texels per side; block space spans at most 48 pixels.
const MAX_FACE_TEXELS: u32 = 48;
/// How far past a face its cover is tested (pixels).
const COVER_PROBE: f64 = 0.01;
const BLOCK_SIDE: f64 = 16.0;

pub struct PartElements {
    pub name: String,
    pub color: [u8; 3],
    pub elements: Vec<Element>,
}

/// Colors a point of the model, given the part index, the point and the outward normal in the
/// script's frame; `None` leaves the part color.
pub type Painter<'a> = &'a dyn Fn(usize, [f64; 3], [f64; 3]) -> Option<[u8; 3]>;

#[derive(Debug, Clone, PartialEq)]
pub struct ModelFace {
    pub direction: Direction,
    /// Texture rectangle in texels: x, y, width, height.
    pub texels: [u32; 4],
    /// The face lies on the block's own side, so a full neighbor block hides it.
    pub on_block_side: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelElement {
    pub part: usize,
    pub element: Element,
    pub faces: Vec<ModelFace>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub elements: Vec<ModelElement>,
    pub texture_side: u32,
    pub rgba: Vec<u8>,
}

impl ModelFace {
    /// The face's UV in Minecraft's 0..16 texture units.
    pub fn uv(&self, texture_side: u32) -> [f64; 4] {
        let [x, y, width, height] = self.texels.map(f64::from);
        let scale = BLOCK_SIDE / f64::from(texture_side);
        [x * scale, y * scale, (x + width) * scale, (y + height) * scale]
    }
}

/// A texture and, face by face, the texel rectangle each samples.
struct Atlas {
    side: u32,
    rgba: Vec<u8>,
    rects: Vec<[u32; 4]>,
}

pub fn build(parts: &[PartElements], painter: Option<Painter>) -> Result<Model, String> {
    let placed: Vec<(usize, Element)> = parts
        .iter()
        .enumerate()
        .flat_map(|(index, part)| part.elements.iter().map(move |element| (index, *element)))
        .collect();
    let mut faces: Vec<(usize, Direction, FaceFrame)> = Vec::new();
    for (slot, (_, element)) in placed.iter().enumerate() {
        for direction in DIRECTIONS {
            let face = frame(element, direction);
            if !is_covered(&placed, slot, element, &face, direction) {
                faces.push((slot, direction, face));
            }
        }
    }
    let Atlas { side: texture_side, rgba, rects } = match painter {
        None => swatches(parts, &placed, &faces)?,
        Some(painter) => painted(parts, &placed, &faces, painter)?,
    };
    let mut elements: Vec<ModelElement> = placed
        .iter()
        .map(|(part, element)| ModelElement { part: *part, element: *element, faces: Vec::new() })
        .collect();
    for ((slot, direction, _), texels) in faces.iter().zip(rects) {
        let on_block_side =
            elements[*slot].element.rotation.is_none() && is_block_side(&elements[*slot].element, *direction);
        elements[*slot].faces.push(ModelFace { direction: *direction, texels, on_block_side });
    }
    Ok(Model { elements, texture_side, rgba })
}

/// One swatch per distinct part color; every face of a part samples its swatch's middle.
fn swatches(
    parts: &[PartElements],
    placed: &[(usize, Element)],
    faces: &[(usize, Direction, FaceFrame)],
) -> Result<Atlas, String> {
    let mut colors: Vec<[u8; 3]> = Vec::new();
    for part in parts {
        if !colors.contains(&part.color) {
            colors.push(part.color);
        }
    }
    let (side, places) = pack(&vec![(SWATCH, SWATCH); colors.len()]).ok_or("too many colors for one texture")?;
    let mut rgba = vec![0; (side * side * 4) as usize];
    for (color, (x, y)) in colors.iter().zip(&places) {
        fill(&mut rgba, side, [*x, *y, SWATCH, SWATCH], |_, _| *color);
    }
    let inset = SWATCH / 4;
    let rects = faces
        .iter()
        .map(|(slot, _, _)| {
            let index = colors
                .iter()
                .position(|color| *color == parts[placed[*slot].0].color)
                .expect("every part color has a swatch");
            let (x, y) = places[index];
            [x + inset, y + inset, SWATCH - 2 * inset, SWATCH - 2 * inset]
        })
        .collect();
    Ok(Atlas { side, rgba, rects })
}

/// Every face gets its own texels, one per model pixel, colored by `painter` at each texel's center.
fn painted(
    parts: &[PartElements],
    placed: &[(usize, Element)],
    faces: &[(usize, Direction, FaceFrame)],
    painter: Painter,
) -> Result<Atlas, String> {
    let texel_count = |length: f64| (length - 1e-6).ceil().clamp(1.0, f64::from(MAX_FACE_TEXELS)) as u32;
    let sizes: Vec<(u32, u32)> =
        faces.iter().map(|(_, _, face)| (texel_count(face.width()), texel_count(face.height()))).collect();
    let (side, places) = pack(&sizes).ok_or("the model's faces do not fit one texture")?;
    let mut rgba = vec![0; (side * side * 4) as usize];
    let to_script = script_frame();
    let mut rects = Vec::with_capacity(faces.len());
    for (((slot, direction, face), (width, height)), (x, y)) in faces.iter().zip(&sizes).zip(&places) {
        let (part, element) = placed[*slot];
        let normal = to_script.direction(placed_direction(&element, direction.normal()));
        fill(&mut rgba, side, [*x, *y, *width, *height], |column, row| {
            let local =
                face.at((f64::from(column) + 0.5) / f64::from(*width), (f64::from(row) + 0.5) / f64::from(*height));
            let point = to_script.point(placed_point(&element, local));
            painter(part, point, normal).unwrap_or(parts[part].color)
        });
        rects.push([*x, *y, *width, *height]);
    }
    Ok(Atlas { side, rgba, rects })
}

fn fill(rgba: &mut [u8], side: u32, [x, y, width, height]: [u32; 4], color: impl Fn(u32, u32) -> [u8; 3]) {
    for row in 0..height {
        for column in 0..width {
            let start = (((y + row) * side + x + column) * 4) as usize;
            let [red, green, blue] = color(column, row);
            rgba[start..start + 4].copy_from_slice(&[red, green, blue, u8::MAX]);
        }
    }
}

/// A face whose probe points, just outside it, all fall inside other unturned elements.
fn is_covered(
    placed: &[(usize, Element)],
    slot: usize,
    element: &Element,
    face: &FaceFrame,
    direction: Direction,
) -> bool {
    let normal = placed_direction(element, direction.normal());
    [(0.5, 0.5), (0.1, 0.1), (0.9, 0.1), (0.1, 0.9), (0.9, 0.9)].iter().all(|(along_u, along_v)| {
        let point = placed_point(element, face.at(*along_u, *along_v));
        let probe = [0, 1, 2].map(|axis| point[axis] + normal[axis] * COVER_PROBE);
        placed.iter().enumerate().any(|(other, (_, cover))| {
            other != slot
                && cover.rotation.is_none()
                && (0..3).all(|axis| probe[axis] > cover.from[axis] && probe[axis] < cover.to[axis])
        })
    })
}

fn is_block_side(element: &Element, direction: Direction) -> bool {
    match direction {
        Direction::Down => element.from[1] <= 0.0,
        Direction::Up => element.to[1] >= BLOCK_SIDE,
        Direction::North => element.from[2] <= 0.0,
        Direction::South => element.to[2] >= BLOCK_SIDE,
        Direction::West => element.from[0] <= 0.0,
        Direction::East => element.to[0] >= BLOCK_SIDE,
    }
}

/// Block space back to the script's frame (the block map is a turn plus a move).
struct ScriptFrame {
    linear: [[f64; 3]; 3],
    offset: [f64; 3],
}

fn script_frame() -> ScriptFrame {
    let forward = to_block_space();
    ScriptFrame {
        linear: [0, 1, 2].map(|row| [0, 1, 2].map(|column| forward.linear[column][row])),
        offset: forward.offset,
    }
}

impl ScriptFrame {
    fn direction(&self, vector: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|row| (0..3).map(|k| self.linear[row][k] * vector[k]).sum())
    }

    fn point(&self, point: [f64; 3]) -> [f64; 3] {
        self.direction([0, 1, 2].map(|axis| point[axis] - self.offset[axis]))
    }
}
