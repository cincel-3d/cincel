//! Error quadrics (Garland and Heckbert) and attribute quadrics (Hoppe): each sums squared
//! distances to planes, or squared attribute changes, as a function of a vertex position. The
//! arithmetic follows meshoptimizer's term by term so both give the same bits.

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3 {
    pub fn minus(self, other: Vector3) -> Vector3 {
        Vector3 { x: self.x - other.x, y: self.y - other.y, z: self.z - other.z }
    }

    pub fn dot(self, other: Vector3) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Vector3) -> Vector3 {
        Vector3 {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    /// Scales to unit length unless zero; returns the length it had.
    fn normalize(&mut self) -> f32 {
        let length = self.dot(*self).sqrt();
        if length > 0.0 {
            self.x /= length;
            self.y /= length;
            self.z /= length;
        }
        length
    }
}

/// a00·x² + a11·y² + a22·z² + 2a10·xy + 2a20·xz + 2a21·yz + 2b0·x + 2b1·y + 2b2·z + c, with the
/// total weight `w` the terms were scaled by.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Quadric {
    a00: f32,
    a11: f32,
    a22: f32,
    a10: f32,
    a20: f32,
    a21: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    c: f32,
    pub w: f32,
}

/// Gradient of one attribute across a triangle: gx·x + gy·y + gz·z + gw, scaled by area.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct QuadricGrad {
    gx: f32,
    gy: f32,
    gz: f32,
    gw: f32,
}

impl QuadricGrad {
    pub fn add(&mut self, other: &QuadricGrad) {
        self.gx += other.gx;
        self.gy += other.gy;
        self.gz += other.gz;
        self.gw += other.gw;
    }
}

impl Quadric {
    pub fn add(&mut self, other: &Quadric) {
        self.a00 += other.a00;
        self.a11 += other.a11;
        self.a22 += other.a22;
        self.a10 += other.a10;
        self.a20 += other.a20;
        self.a21 += other.a21;
        self.b0 += other.b0;
        self.b1 += other.b1;
        self.b2 += other.b2;
        self.c += other.c;
        self.w += other.w;
    }

    /// The plane a·x + b·y + c·z + d = 0 (unit normal), weighted by `w`.
    fn from_plane(a: f32, b: f32, c: f32, d: f32, w: f32) -> Quadric {
        let (aw, bw, cw, dw) = (a * w, b * w, c * w, d * w);
        Quadric {
            a00: a * aw,
            a11: b * bw,
            a22: c * cw,
            a10: a * bw,
            a20: a * cw,
            a21: b * cw,
            b0: a * dw,
            b1: b * dw,
            b2: c * dw,
            c: d * dw,
            w,
        }
    }

    /// Squared distance to a point, weighted by `w`.
    pub fn from_point(p: Vector3, w: f32) -> Quadric {
        Quadric {
            a00: w,
            a11: w,
            a22: w,
            a10: 0.0,
            a20: 0.0,
            a21: 0.0,
            b0: -p.x * w,
            b1: -p.y * w,
            b2: -p.z * w,
            c: (p.x * p.x + p.y * p.y + p.z * p.z) * w,
            w,
        }
    }

    /// The triangle's plane, weighted by the square root of its area so error grows linearly.
    pub fn from_triangle(p0: Vector3, p1: Vector3, p2: Vector3, weight: f32) -> Quadric {
        let mut normal = p1.minus(p0).cross(p2.minus(p0));
        let area = normal.normalize();
        let distance = normal.dot(p0);
        Quadric::from_plane(normal.x, normal.y, normal.z, -distance, area.sqrt() * weight)
    }

    /// The plane through edge p0-p1 perpendicular to the triangle, weighted by the edge length:
    /// it keeps an open edge from sliding sideways.
    pub fn from_triangle_edge(p0: Vector3, p1: Vector3, p2: Vector3, weight: f32) -> Quadric {
        let p10 = p1.minus(p0);
        let length_squared = p10.dot(p10);
        let length = length_squared.sqrt();
        let p20 = p2.minus(p0);
        let projection = p20.x * p10.x + p20.y * p10.y + p20.z * p10.z;
        // p10 is not unit length, so p20 is scaled by its squared length instead of dividing.
        let mut perpendicular = Vector3 {
            x: p20.x * length_squared - p10.x * projection,
            y: p20.y * length_squared - p10.y * projection,
            z: p20.z * length_squared - p10.z * projection,
        };
        perpendicular.normalize();
        let distance = perpendicular.dot(p0);
        Quadric::from_plane(perpendicular.x, perpendicular.y, perpendicular.z, -distance, length * weight)
    }

    /// (interpolated attribute − attribute)² over the triangle for every attribute, weighted by
    /// area; the parts that depend on the attribute value go to `gradients`.
    pub fn from_attributes(corners: [Vector3; 3], values: [&[f32]; 3], gradients: &mut [QuadricGrad]) -> Quadric {
        let [p0, p1, p2] = corners;
        let (v0, v1) = (p1.minus(p0), p2.minus(p0));
        let normal = v0.cross(v1);
        let w = normal.dot(normal).sqrt() * 0.5;
        // Barycentric gradients: d_ij are dot products of the edge vectors.
        let (d00, d01, d11) = (v0.dot(v0), v0.dot(v1), v1.dot(v1));
        let denominator = d00 * d11 - d01 * d01;
        let reciprocal = if denominator == 0.0 { 0.0 } else { 1.0 / denominator };
        let gx1 = (d11 * v0.x - d01 * v1.x) * reciprocal;
        let gx2 = (d00 * v1.x - d01 * v0.x) * reciprocal;
        let gy1 = (d11 * v0.y - d01 * v1.y) * reciprocal;
        let gy2 = (d00 * v1.y - d01 * v0.y) * reciprocal;
        let gz1 = (d11 * v0.z - d01 * v1.z) * reciprocal;
        let gz2 = (d00 * v1.z - d01 * v0.z) * reciprocal;
        let mut q = Quadric { w, ..Quadric::default() };
        for (k, gradient) in gradients.iter_mut().enumerate() {
            let (a0, a1, a2) = (values[0][k], values[1][k], values[2][k]);
            let gx = gx1 * (a1 - a0) + gx2 * (a2 - a0);
            let gy = gy1 * (a1 - a0) + gy2 * (a2 - a0);
            let gz = gz1 * (a1 - a0) + gz2 * (a2 - a0);
            let gw = a0 - p0.x * gx - p0.y * gy - p0.z * gz;
            q.a00 += w * (gx * gx);
            q.a11 += w * (gy * gy);
            q.a22 += w * (gz * gz);
            q.a10 += w * (gy * gx);
            q.a20 += w * (gz * gx);
            q.a21 += w * (gz * gy);
            q.b0 += w * (gx * gw);
            q.b1 += w * (gy * gw);
            q.b2 += w * (gz * gw);
            q.c += w * (gw * gw);
            *gradient = QuadricGrad { gx: w * gx, gy: w * gy, gz: w * gz, gw: w * gw };
        }
        q
    }

    fn evaluate(&self, v: Vector3) -> f32 {
        let mut rx = (self.b0 + self.a10 * v.y) * 2.0;
        let mut ry = (self.b1 + self.a21 * v.z) * 2.0;
        let mut rz = (self.b2 + self.a20 * v.x) * 2.0;
        rx += self.a00 * v.x;
        ry += self.a11 * v.y;
        rz += self.a22 * v.z;
        self.c + rx * v.x + ry * v.y + rz * v.z
    }

    /// Position error at `v`, normalized by the quadric's weight.
    pub fn error(&self, v: Vector3) -> f32 {
        let scale = if self.w == 0.0 { 0.0 } else { 1.0 / self.w };
        self.evaluate(v).abs() * scale
    }

    /// Attribute error at `v` with attribute values `values`; left unnormalized so it keeps the
    /// edge scaling that makes it comparable to position error.
    pub fn attribute_error(&self, gradients: &[QuadricGrad], v: Vector3, values: &[f32]) -> f32 {
        let mut r = self.evaluate(v);
        for (gradient, &a) in gradients.iter().zip(values) {
            let g = v.x * gradient.gx + v.y * gradient.gy + v.z * gradient.gz + gradient.gw;
            r += a * (a * self.w - 2.0 * g);
        }
        r.abs()
    }
}
