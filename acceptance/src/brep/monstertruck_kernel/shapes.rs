//! Monstertruck solids for the suite's building blocks: boxes, cylinders, discs and sketch
//! profiles placed on a plane, plus the suite's rigid motion.

use crate::brep::kernel::Failure;
use crate::brep::sketch::{PlanarLoop, Segment};
use crate::brep::spec;
use monstertruck::modeling::builder::{self, SweepAngle};
use monstertruck::modeling::{
    BoundingBox, EuclideanSpace, Face, InnerSpace, Matrix4, Point3, Rad, Solid, Vector3, Wire, primitive,
};

/// Arcs a full circle is built from; monstertruck needs at least two for a closed revolve.
pub const CIRCLE_DIVISION: usize = 4;

/// A sketch plane: a profile's (u, v) maps to `origin + u·u_axis + v·v_axis`, normal `u × v`.
#[derive(Debug, Clone, Copy)]
pub struct SketchPlane {
    pub origin: Point3,
    pub u_axis: Vector3,
    pub v_axis: Vector3,
}

impl SketchPlane {
    /// The plane z = `height`, u = x, v = y, normal +z.
    pub fn horizontal(height: f64) -> Self {
        Self { origin: Point3::new(0.0, 0.0, height), u_axis: Vector3::unit_x(), v_axis: Vector3::unit_y() }
    }

    /// The xz plane, u = x, v = z, normal -y.
    pub fn xz() -> Self {
        Self { origin: Point3::origin(), u_axis: Vector3::unit_x(), v_axis: Vector3::unit_z() }
    }

    pub fn normal(&self) -> Vector3 {
        self.u_axis.cross(self.v_axis)
    }

    fn point(&self, [u, v]: [f64; 2]) -> Point3 {
        self.origin + self.u_axis * u + self.v_axis * v
    }
}

pub fn point(coordinates: [f64; 3]) -> Point3 {
    Point3::from(coordinates)
}

pub fn vector(coordinates: [f64; 3]) -> Vector3 {
    Vector3::from(coordinates)
}

pub fn box_solid(min: [f64; 3], max: [f64; 3]) -> Solid {
    primitive::cuboid(BoundingBox::from_iter([point(min), point(max)]))
}

/// A unit vector perpendicular to `direction`.
fn perpendicular(direction: Vector3) -> Vector3 {
    let helper = if direction.x.abs() < 0.9 { Vector3::unit_x() } else { Vector3::unit_y() };
    direction.cross(helper).normalize()
}

/// A flat disc centred at `center` whose face normal is `normal`.
pub fn disc(center: Point3, normal: Vector3, radius: f64) -> Result<Face, Failure> {
    let axis = normal.normalize();
    let seed = builder::vertex(center + perpendicular(axis) * radius);
    // Revolving counter-clockwise about the normal makes the attached plane face along it.
    let rim: Wire = builder::revolve(&seed, center, axis, SweepAngle::Closed, CIRCLE_DIVISION);
    builder::try_attach_plane(&[rim]).map_err(|error| Failure::Refused(format!("disco: {error}")))
}

/// A cylinder whose base disc is centred at `base`, running `height` along `axis`.
pub fn cylinder(base: [f64; 3], axis: [f64; 3], radius: f64, height: f64) -> Result<Solid, Failure> {
    let direction = vector(axis).normalize();
    Ok(builder::extrude(&disc(point(base), direction, radius)?, direction * height))
}

/// The closed loop as a wire on `plane`.
pub fn profile_wire(plane: &SketchPlane, profile: &PlanarLoop) -> Wire {
    let vertices: Vec<_> = profile.spans().map(|(from, _)| builder::vertex(plane.point(from))).collect();
    let count = vertices.len();
    profile
        .spans()
        .enumerate()
        .map(|(index, (_, segment))| {
            let (start, end) = (&vertices[index], &vertices[(index + 1) % count]);
            match segment {
                Segment::Line { .. } => builder::line(start, end),
                Segment::Arc { via, .. } => builder::circle_arc(start, end, plane.point(via)),
            }
        })
        .collect()
}

/// The loop as a planar face whose normal is the plane's.
pub fn profile_face(plane: &SketchPlane, profile: &PlanarLoop) -> Result<Face, Failure> {
    builder::try_attach_plane(&[profile_wire(plane, profile)])
        .map_err(|error| Failure::Refused(format!("perfil: {error}")))
}

/// The profile swept straight along `direction` (its length included).
pub fn extrude_profile(plane: &SketchPlane, profile: &PlanarLoop, direction: Vector3) -> Result<Solid, Failure> {
    let face = profile_face(plane, profile)?;
    // An extrusion is inside out unless the face looks along the direction of travel.
    let face = if plane.normal().dot(direction) < 0.0 { face.inverse() } else { face };
    Ok(builder::extrude(&face, direction))
}

/// The suite's rigid motion: rotation about `ROTATION_AXIS` through the origin, then translation.
pub fn rigid_motion() -> Matrix4 {
    let rotation = Matrix4::from_axis_angle(vector(spec::ROTATION_AXIS).normalize(), Rad(spec::ROTATION_ANGLE));
    Matrix4::from_translation(vector(spec::TRANSLATION)) * rotation
}

pub fn moved(solid: &Solid, motion: Matrix4) -> Solid {
    builder::transformed(solid, motion)
}

/// The through-hole plate, the base of several cases.
pub fn through_hole_plate() -> Result<Solid, Failure> {
    let [center_x, center_y] = spec::PLATE_CENTER;
    let height = spec::PLATE_MAX[2] + 2.0 * spec::OVERSHOOT;
    let hole = cylinder([center_x, center_y, -spec::OVERSHOOT], [0.0, 0.0, 1.0], spec::HOLE_RADIUS, height)?;
    super::booleans::cut(&box_solid([0.0; 3], spec::PLATE_MAX), &hole)
}
