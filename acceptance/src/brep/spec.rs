//! Dimensions of every part in the B-rep suite, in millimetres: the one place every kernel
//! adapter reads, so all kernels build exactly the same geometry.

/// Cutting tools reach this far past the faces they pass through, so no tool cap lies flush.
pub const OVERSHOOT: f64 = 1.0;

// Plate [0, 40] × [0, 30] × [0, 10]: the base of the hole, boss, offset, split and contact cases.
pub const PLATE_MAX: [f64; 3] = [40.0, 30.0, 10.0];
pub const PLATE_CENTER: [f64; 2] = [20.0, 15.0];
pub const HOLE_RADIUS: f64 = 4.0;
pub const BLIND_HOLE_DEPTH: f64 = 6.0;
pub const BOSS_RADIUS: f64 = 4.0;
pub const BOSS_BASE_Z: f64 = 5.0;
pub const BOSS_TOP_Z: f64 = 20.0;

// Plain cylinder primitive, axis +z from the origin.
pub const CYLINDER_RADIUS: f64 = 4.0;
pub const CYLINDER_HEIGHT: f64 = 12.0;

// Bolt pattern: plate [0, 100]² × [0, 10] with a 4 × 4 grid of through holes.
pub const PATTERN_PLATE_MAX: [f64; 3] = [100.0, 100.0, 10.0];
pub const PATTERN_HOLE_RADIUS: f64 = 3.0;
pub const PATTERN_COORDINATES: [f64; 4] = [20.0, 40.0, 60.0, 80.0];

// Common: box [-10, 10]² × [0, 10] intersected with a z cylinder of radius 12 at the origin.
pub const COMMON_BOX_HALF: f64 = 10.0;
pub const COMMON_BOX_HEIGHT: f64 = 10.0;
pub const COMMON_CYLINDER_RADIUS: f64 = 12.0;

// Pipes: the main run lies on the x axis, x ∈ [-30, 30]; the branch rises along +z from the origin.
pub const PIPE_LENGTH: f64 = 60.0;
pub const PIPE_OUTER_RADIUS: f64 = 10.0;
pub const PIPE_INNER_RADIUS: f64 = 8.0;
pub const BRANCH_OUTER_RADIUS: f64 = 6.0;
pub const BRANCH_INNER_RADIUS: f64 = 4.0;
pub const BRANCH_HEIGHT: f64 = 25.0;
/// The cross-cut cutter runs along z over [-15, 15], through the solid main cylinder.
pub const CROSS_CUTTER_HALF_LENGTH: f64 = 15.0;

// Blends: the cube is [0, 20]³; its blended edge is the vertical one at x = y = 20.
pub const CUBE_SIZE: f64 = 20.0;
pub const EDGE_FILLET_RADIUS: f64 = 3.0;
/// Fillet on all four top edges of the plate.
pub const TOP_FILLET_RADIUS: f64 = 2.0;
/// Fillet on the top rim of the plate's through hole.
pub const RIM_FILLET_RADIUS: f64 = 1.0;
pub const CHAMFER_DISTANCE: f64 = 2.0;

// Enclosure: box [0, 40] × [0, 30] × [0, 20] shelled inward, open at the top face z = 20.
pub const ENCLOSURE_MAX: [f64; 3] = [40.0, 30.0, 20.0];
pub const WALL_THICKNESS: f64 = 2.0;
/// Fillet on the four vertical edges before shelling.
pub const ENCLOSURE_CORNER_RADIUS: f64 = 5.0;

/// L profile in the xz plane (u = x, v = z), counter-clockwise seen from -y, extruded along +y.
pub const L_PROFILE: [[f64; 2]; 6] = [[0.0, 0.0], [60.0, 0.0], [60.0, 8.0], [8.0, 8.0], [8.0, 50.0], [0.0, 50.0]];
pub const L_DEPTH: f64 = 40.0;

// Bowl: revolved about z; both walls are arcs about (x, z) = (0, 40), the rim at z = 40.
pub const BOWL_ARC_CENTER: [f64; 2] = [0.0, 40.0];
pub const BOWL_OUTER_RADIUS: f64 = 50.0;
pub const BOWL_INNER_RADIUS: f64 = 46.0;
/// Height of the inner floor; the outer foot is at z = 0.
pub const BOWL_FLOOR_Z: f64 = 6.0;

// Sweeps of a circle.
pub const SWEEP_PROFILE_RADIUS: f64 = 2.0;
/// Straight path from the origin to (0, 0, 30).
pub const SWEEP_LINE_LENGTH: f64 = 30.0;
/// Quarter-circle path about the z axis from (20, 0, 0) to (0, 20, 0).
pub const SWEEP_ARC_RADIUS: f64 = 20.0;
/// Helix about the z axis starting at (5, 0, 0); the wire circle lies in the xz plane.
pub const HELIX_RADIUS: f64 = 5.0;
pub const HELIX_PITCH: f64 = 4.0;
pub const HELIX_TURNS: f64 = 2.0;
pub const HELIX_WIRE_RADIUS: f64 = 1.0;

// Lofts along +z.
/// Ruled loft between centred squares of these half sides at z = 0 and z = LOFT_RULED_HEIGHT.
pub const LOFT_RULED_HALF_SIDES: [f64; 2] = [2.0, 1.0];
pub const LOFT_RULED_HEIGHT: f64 = 3.0;
/// Smooth loft through centred circles, each (z, radius).
pub const LOFT_SMOOTH_SECTIONS: [[f64; 2]; 3] = [[0.0, 2.0], [3.0, 1.5], [6.0, 2.0]];

// Rigid motion used by the transform and rotated-boolean cases: rotation about the axis
// through the origin, then the translation.
pub const ROTATION_AXIS: [f64; 3] = [1.0, 2.0, 3.0];
pub const ROTATION_ANGLE: f64 = 0.7;
pub const TRANSLATION: [f64; 3] = [5.0, -3.0, 2.0];

// Split of the through-hole plate by an oblique plane.
pub const SPLIT_POINT: [f64; 3] = [20.0, 15.0, 5.0];
pub const SPLIT_NORMAL: [f64; 3] = [1.0, 0.0, 1.0];

// Offset of the through-hole plate: its top face out by 2, its hole wall by 1 (radius 4 → 3).
pub const TOP_FACE_OFFSET: f64 = 2.0;
pub const HOLE_WALL_OFFSET: f64 = 1.0;

// Motor-mount bracket (the arris README part): the L profile, a boss along +x at
// (8, 20, 32), a bore through it, and two counterbored bolt holes in the base leg.
pub const BRACKET_BOSS_CENTER: [f64; 3] = [8.0, 20.0, 32.0];
pub const BRACKET_BOSS_RADIUS: f64 = 14.0;
pub const BRACKET_BOSS_LENGTH: f64 = 12.0;
pub const BRACKET_BORE_RADIUS: f64 = 8.0;
/// The bore starts at x = -1 and runs 23 along +x.
pub const BRACKET_BORE_LENGTH: f64 = 23.0;
pub const BRACKET_HOLE_X: f64 = 40.0;
pub const BRACKET_HOLE_YS: [f64; 2] = [8.0, 32.0];
pub const BRACKET_HOLE_RADIUS: f64 = 3.5;
/// Bolt holes run from z = -1 for this length.
pub const BRACKET_HOLE_LENGTH: f64 = 10.0;
pub const BRACKET_WELL_RADIUS: f64 = 6.0;
/// Counterbore wells run from z = 5 for this length (the leg top is z = 8).
pub const BRACKET_WELL_BASE_Z: f64 = 5.0;
pub const BRACKET_WELL_LENGTH: f64 = 4.0;
/// Fillet on the concave bend edge at x = 8, z = 8.
pub const BRACKET_BEND_FILLET: f64 = 4.0;
/// Fillet on the counterbore top rims at z = 8.
pub const BRACKET_RIM_FILLET: f64 = 0.8;
/// Chamfer on the boss's end rim at x = 20.
pub const BRACKET_LIP_CHAMFER: f64 = 1.5;

// Hex nut: hexagon centred on the z axis (a vertex on +x), z ∈ [0, 8], bore chamfered both ends.
pub const NUT_ACROSS_FLATS: f64 = 17.0;
pub const NUT_HEIGHT: f64 = 8.0;
pub const NUT_BORE_RADIUS: f64 = 5.0;
pub const NUT_CHAMFER: f64 = 0.8;

// Flange: disc z ∈ [0, 10], hub z ∈ [5, 30], central bore, bolt circle, two fillets.
pub const FLANGE_RADIUS: f64 = 50.0;
pub const FLANGE_THICKNESS: f64 = 10.0;
pub const HUB_RADIUS: f64 = 20.0;
pub const HUB_BASE_Z: f64 = 5.0;
pub const HUB_TOP_Z: f64 = 30.0;
pub const FLANGE_BORE_RADIUS: f64 = 10.0;
pub const BOLT_CIRCLE_RADIUS: f64 = 35.0;
pub const BOLT_HOLE_RADIUS: f64 = 4.0;
/// Bolt holes sit at angles k · 60° from +x.
pub const BOLT_COUNT: usize = 6;
/// Concave fillet where the hub meets the disc top (circle r = 20, z = 10).
pub const HUB_FILLET_RADIUS: f64 = 3.0;
/// Convex fillet on the disc's outer top rim (circle r = 50, z = 10).
pub const FLANGE_RIM_FILLET_RADIUS: f64 = 2.0;

// Rotated booleans.
/// Cube [-10, 10]³ minus a z cylinder through it, both moved by the rigid motion first.
pub const ROTATED_CUBE_HALF: f64 = 10.0;
pub const ROTATED_HOLE_RADIUS: f64 = 4.0;
/// Box [-5, 5]² × [0, 10] fused with its copy turned 45° about the z axis.
pub const TURNED_SQUARE_HALF: f64 = 5.0;
pub const TURNED_SQUARE_HEIGHT: f64 = 10.0;

// Contact cases.
/// Coplanar fuse: cube [0, 10]³ plus box [10, 20] × [0, 5] × [0, 10], sharing the plane x = 10.
pub const COPLANAR_SECOND_BOX: [[f64; 3]; 2] = [[10.0, 0.0, 0.0], [20.0, 5.0, 10.0]];
/// Edge contact: cube [0, 10]³ plus box [10, 20] × [10, 20] × [0, 10], touching along a line.
pub const EDGE_TOUCH_SECOND_BOX: [[f64; 3]; 2] = [[10.0, 10.0, 0.0], [20.0, 20.0, 10.0]];
pub const CONTACT_CUBE_SIZE: f64 = 10.0;
/// Tangent fuse: the plate plus an x-axis cylinder from (0, 15, 14), radius 4, length 40,
/// resting on the plate's top face along a line.
pub const TANGENT_CYLINDER_RADIUS: f64 = 4.0;
/// Flush pocket: the plate minus box [10, 30] × [10, 20] × [5, 10], its top flush with the plate's.
pub const POCKET_BOX: [[f64; 3]; 2] = [[10.0, 10.0, 5.0], [30.0, 20.0, 10.0]];
