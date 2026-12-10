//! Subdivision smoothing: the solid's triangles are rebuilt into a quad cage, subdivided with
//! Catmull–Clark until the surface settles within the chord error, and moved onto the limit
//! surface; edges a selector names or folded past an angle stay creased.

use crate::error::KernelError;
use crate::imported::ImportedFace;
use crate::labels::FaceRole;
use crate::solid::Solid;
use cincel_select::{FaceName, Selector};
use cincel_subdivide::{EdgeKey, chord_error, edge_key, from_triangles, subdivide_once, to_limit_surface};
use std::collections::{BTreeSet, HashMap, HashSet};

const OPERATION: &str = "smooth";
/// Each level quadruples the faces; past this many the next level is not taken.
const MAX_QUADS: usize = 200_000;
const MAX_LEVELS: usize = 6;

/// Which edges stay sharp: those a selector names, and those folded more than an angle.
#[derive(Debug, Clone, Copy, Default)]
pub struct Creases<'a> {
    pub selector: Option<&'a str>,
    pub angle_degrees: Option<f64>,
}

/// A face name split the way selectors and imports need it.
struct Name {
    source: String,
    text: String,
}

impl Solid {
    pub fn smoothed(&self, creases: Creases, max_deviation: f64) -> Result<Solid, KernelError> {
        let part = self.to_part("smooth", Default::default());
        let names: Vec<Name> = part.faces.iter().map(|face| self.split_name(&face.label)).collect();
        let positions = &part.mesh.positions;
        let triangles = &part.mesh.triangles;
        let groups = &part.mesh.triangle_faces;
        let creased = creased_edges(positions, triangles, groups, &names, creases)?;
        // One level always: the limit-surface step needs an all-quad mesh.
        let mut mesh = subdivide_once(&from_triangles(positions, triangles, groups, creased));
        for _ in 1..MAX_LEVELS {
            if mesh.faces.len() * 4 > MAX_QUADS {
                break;
            }
            let next = subdivide_once(&mesh);
            if chord_error(&mesh, &next) < max_deviation {
                break;
            }
            mesh = next;
        }
        let limit = to_limit_surface(&mesh);
        let (triangles, groups) = limit.triangles();
        let faces: Vec<ImportedFace> = names
            .iter()
            .map(|name| {
                let role = name.text.strip_prefix(&format!("{}.", name.source)).unwrap_or(&name.text).to_string();
                ImportedFace { source: name.source.clone(), role: FaceRole { role, smooth: true } }
            })
            .collect();
        Solid::from_labeled_mesh(OPERATION, &limit.positions, &triangles, &groups, &faces)
    }

    fn split_name(&self, text: &str) -> Name {
        let source =
            self.labels().source_named_by(text).unwrap_or_else(|| text.split('.').next().unwrap_or(text)).to_string();
        Name { source, text: text.to_string() }
    }
}

fn creased_edges(
    positions: &[[f64; 3]],
    triangles: &[[u32; 3]],
    groups: &[u32],
    names: &[Name],
    creases: Creases,
) -> Result<HashSet<EdgeKey>, KernelError> {
    let selector = creases.selector.map(Selector::parse);
    let fold_limit = creases.angle_degrees.map(f64::to_radians);
    let mut by_ends: HashMap<(u32, u32), usize> = HashMap::with_capacity(triangles.len() * 3);
    for (index, triangle) in triangles.iter().enumerate() {
        for corner in 0..3 {
            by_ends.insert((triangle[corner], triangle[(corner + 1) % 3]), index);
        }
    }
    let mut creased = HashSet::new();
    let mut selector_matched = false;
    for (&(from, to), &first) in &by_ends {
        let Some(&second) = by_ends.get(&(to, from)) else { continue };
        let (one, other) = (&names[groups[first] as usize], &names[groups[second] as usize]);
        let named = one.text != other.text
            && selector.as_ref().is_some_and(|selector| {
                selector.picks_edge(
                    FaceName { source: &one.source, text: &one.text },
                    FaceName { source: &other.source, text: &other.text },
                )
            });
        selector_matched |= named;
        let folded =
            fold_limit.is_some_and(|limit| fold_angle(positions, &triangles[first], &triangles[second]) > limit);
        if named || folded {
            creased.insert(edge_key(from, to));
        }
    }
    if let (Some(text), false) = (creases.selector, selector_matched) {
        let listed: Vec<&str> =
            names.iter().map(|name| name.text.as_str()).collect::<BTreeSet<_>>().into_iter().collect();
        return Err(KernelError::Refused {
            operation: OPERATION,
            message: format!(
                "{OPERATION}: \"{text}\" matches no edge between two faces; faces here: {}",
                listed.join(", ")
            ),
        });
    }
    Ok(creased)
}

/// The angle between the two triangles' normals: 0 when flat, near 180° when folded back.
fn fold_angle(positions: &[[f64; 3]], first: &[u32; 3], second: &[u32; 3]) -> f64 {
    let [a, b] = [first, second].map(|triangle| normal(positions, triangle));
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos()
}

fn normal(positions: &[[f64; 3]], triangle: &[u32; 3]) -> [f64; 3] {
    let [p, q, r] = triangle.map(|vertex| positions[vertex as usize]);
    let (u, v) = ([0, 1, 2].map(|axis| q[axis] - p[axis]), [0, 1, 2].map(|axis| r[axis] - p[axis]));
    let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt().max(f64::MIN_POSITIVE);
    cross.map(|value| value / length)
}
