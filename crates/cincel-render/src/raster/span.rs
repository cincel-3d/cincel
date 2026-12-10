//! Writes one row segment of a triangle whose samples are all covered: depth test and attribute
//! stores as branch-free selects over plain slices, which the compiler vectorizes.

use super::{Band, NORMAL_SCALE};

/// A value along the segment: `at_start + per_sample * offset`.
#[derive(Clone, Copy)]
pub(super) struct Ramp {
    pub at_start: f32,
    pub per_sample: f32,
}

impl Ramp {
    fn at(self, offset: f32) -> f32 {
        self.at_start + self.per_sample * offset
    }
}

/// Depth and the three normal components along one segment.
pub(super) struct SegmentRamps {
    pub depth: Ramp,
    pub normal: [Ramp; 3],
}

/// Depth-tests and writes samples `start..start + length` of the band.
pub(super) fn write_segment(band: &mut Band, start: usize, length: usize, ramps: &SegmentRamps, part_id: u16) {
    let end = start + length;
    let depths = &mut band.depth[start..end];
    let parts = &mut band.part_ids[start..end];
    let [normal_x, normal_y, normal_z] = &mut band.normals;
    let (normal_x, normal_y, normal_z) =
        (&mut normal_x[start..end], &mut normal_y[start..end], &mut normal_z[start..end]);
    let [ramp_x, ramp_y, ramp_z] = ramps.normal;
    // Same-length slices and one index let the compiler drop bounds checks and vectorize.
    for offset in 0..length {
        let position = offset as f32;
        let depth = ramps.depth.at(position);
        let is_closer = depth < depths[offset];
        let select = |new: i16, old: i16| if is_closer { new } else { old };
        depths[offset] = if is_closer { depth } else { depths[offset] };
        parts[offset] = if is_closer { part_id } else { parts[offset] };
        normal_x[offset] = select(quantize(ramp_x.at(position)), normal_x[offset]);
        normal_y[offset] = select(quantize(ramp_y.at(position)), normal_y[offset]);
        normal_z[offset] = select(quantize(ramp_z.at(position)), normal_z[offset]);
    }
}

fn quantize(component: f32) -> i16 {
    (component * NORMAL_SCALE) as i16
}
