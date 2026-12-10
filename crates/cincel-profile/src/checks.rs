//! The lines a run adds for the active profile: what the target engine or printer will refuse or
//! change, named by part so the agent can fix it before exporting.

use crate::profile::Profile;
use crate::rules::{ROBLOX_STUD_METERS, ROBLOX_TRIANGLE_LIMIT};
use cincel_scene::{Part, Scene};

/// Roblox caps every axis of a part at 2048 studs (BasePart.Size).
const ROBLOX_MAX_PART_STUDS: f64 = 2048.0;
/// Printers bridge overhangs up to about 45° from vertical without supports.
const OVERHANG_LIMIT_DEGREES: f64 = 45.0;
/// Overhang below this share of a part's surface is a chamfer edge, not worth a line.
const OVERHANG_REPORT_SHARE: f64 = 0.01;
/// Faces this close to the bed or to another part rest on it and need no support (scene units).
const CONTACT_TOLERANCE: f64 = 1e-6;

type Bounds = ([f64; 3], [f64; 3]);

/// One line per problem the profile's target would have with `scene`; empty when all fits.
pub fn check(profile: &Profile, scene: &Scene) -> Vec<String> {
    match profile {
        Profile::Roblox => roblox(scene),
        Profile::Print => print(scene),
        Profile::General | Profile::Unity | Profile::Godot | Profile::MinecraftJava { .. } => Vec::new(),
    }
}

fn roblox(scene: &Scene) -> Vec<String> {
    let studs_per_unit = scene.units.meters_per_unit() / ROBLOX_STUD_METERS;
    let mut lines = Vec::new();
    for part in &scene.parts {
        let triangles = part.mesh.triangles.len();
        if triangles > ROBLOX_TRIANGLE_LIMIT {
            lines.push(format!(
                "roblox: `{}` has {triangles} tris > {ROBLOX_TRIANGLE_LIMIT}; export splits it into {} MeshParts",
                part.name,
                triangles.div_ceil(ROBLOX_TRIANGLE_LIMIT)
            ));
        }
        let Some((low, high)) = cincel_scene::bounds(&part.mesh.positions) else { continue };
        let longest = (0..3).map(|axis| (high[axis] - low[axis]) * studs_per_unit).fold(0.0, f64::max);
        if longest > ROBLOX_MAX_PART_STUDS {
            lines.push(format!(
                "roblox: `{}` is {longest:.0} studs long > {ROBLOX_MAX_PART_STUDS:.0} max part size; split it into parts",
                part.name
            ));
        }
    }
    lines
}

fn print(scene: &Scene) -> Vec<String> {
    let Some((low, _)) = scene.bounds() else { return Vec::new() };
    let boxes: Vec<Option<Bounds>> =
        scene.parts.iter().map(|part| cincel_scene::bounds(&part.mesh.positions)).collect();
    scene
        .parts
        .iter()
        .enumerate()
        .filter_map(|(index, part)| {
            let others: Vec<Bounds> = boxes
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .filter_map(|(_, bounds)| *bounds)
                .collect();
            let share = overhang_share(part, low[2], &others);
            (share > OVERHANG_REPORT_SHARE).then(|| {
                format!(
                    "impresion-3d: {:.0}% of `{}` overhangs past {OVERHANG_LIMIT_DEGREES:.0}° and needs supports",
                    share * 100.0,
                    part.name
                )
            })
        })
        .collect()
}

/// Share of the part's area facing down more steeply than the printer bridges, neither on the
/// bed nor resting on or inside another part (the parts print as one body).
fn overhang_share(part: &Part, bed: f64, others: &[Bounds]) -> f64 {
    let steepest_down = -OVERHANG_LIMIT_DEGREES.to_radians().sin();
    let (mut overhang, mut total) = (0.0, 0.0);
    for triangle in &part.mesh.triangles {
        let [a, b, c] = triangle.map(|vertex| part.mesh.positions[vertex as usize]);
        let (ab, ac) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let cross = [ab[1] * ac[2] - ab[2] * ac[1], ab[2] * ac[0] - ab[0] * ac[2], ab[0] * ac[1] - ab[1] * ac[0]];
        let double_area = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        if double_area == 0.0 {
            continue;
        }
        total += double_area;
        let on_bed = [a, b, c].iter().all(|corner| corner[2] - bed < CONTACT_TOLERANCE);
        let centroid = [0, 1, 2].map(|axis| (a[axis] + b[axis] + c[axis]) / 3.0);
        let on_other = others.iter().any(|bounds| contains(bounds, centroid));
        if cross[2] / double_area < steepest_down && !on_bed && !on_other {
            overhang += double_area;
        }
    }
    if total == 0.0 { 0.0 } else { overhang / total }
}

fn contains((low, high): &Bounds, point: [f64; 3]) -> bool {
    (0..3).all(|axis| point[axis] >= low[axis] - CONTACT_TOLERANCE && point[axis] <= high[axis] + CONTACT_TOLERANCE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cincel_scene::{FaceGroup, Material, TriangleMesh};

    /// An axis-aligned box from `low` to `high`, wound outward.
    fn block(name: &str, low: [f64; 3], high: [f64; 3]) -> Part {
        let corner = |index: usize| [0, 1, 2].map(|axis| if index >> axis & 1 == 1 { high[axis] } else { low[axis] });
        let positions = (0..8).map(corner).collect();
        let triangles = vec![
            [0, 2, 1],
            [1, 2, 3],
            [4, 5, 6],
            [5, 7, 6],
            [0, 1, 4],
            [1, 5, 4],
            [2, 6, 3],
            [3, 6, 7],
            [0, 4, 2],
            [2, 4, 6],
            [1, 3, 5],
            [3, 7, 5],
        ];
        let mesh = TriangleMesh { positions, triangles, triangle_faces: vec![0; 12] };
        Part {
            name: name.into(),
            mesh,
            faces: vec![FaceGroup { label: "box".into(), smooth: false }],
            material: Material::default(),
        }
    }

    #[test]
    fn stacked_blocks_need_no_support_but_a_floating_one_does() {
        let base = block("base", [0.0; 3], [10.0, 10.0, 10.0]);
        let top = block("top", [2.0, 2.0, 10.0], [8.0, 8.0, 14.0]);
        let floating = block("cloud", [20.0, 0.0, 5.0], [24.0, 4.0, 9.0]);
        let scene = Scene { units: Default::default(), parts: vec![base, top, floating] };
        let lines = check(&Profile::Print, &scene);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("`cloud`"), "{lines:?}");
    }

    #[test]
    fn roblox_flags_parts_longer_than_2048_studs() {
        let wall = block("wall", [0.0; 3], [600_000.0, 10.0, 10.0]);
        let lines = check(&Profile::Roblox, &Scene { units: Default::default(), parts: vec![wall] });
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("2143 studs"), "{lines:?}");
    }
}
