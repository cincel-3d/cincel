//! Hashable forms of sweep and loft inputs (outlines, paths, sections), so those primitives can live
//! in the hash-consed graph, and their conversion to the exact kernel's types.

use crate::number::{Number, values};
use cincel_brep::{Outline, PathSpec, Section};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OutlineKey {
    Polygon(Vec<[Number; 2]>),
    Circle { center: [Number; 2], radius: Number },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PathKey {
    Points { points: Vec<[Number; 3]>, bend: Number },
    Smooth { points: Vec<[Number; 3]> },
    Helix { radius: Number, pitch: Number, turns: Number },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SectionKey {
    pub z: Number,
    pub outline: OutlineKey,
}

impl OutlineKey {
    pub fn outline(&self) -> Outline {
        match self {
            OutlineKey::Polygon(points) => Outline::Polygon(points.iter().map(|point| values(*point)).collect()),
            OutlineKey::Circle { center, radius } => Outline::Circle { center: values(*center), radius: radius.0 },
        }
    }
}

impl PathKey {
    pub fn path(&self) -> PathSpec {
        let points = |list: &[[Number; 3]]| list.iter().map(|point| values(*point)).collect();
        match self {
            PathKey::Points { points: list, bend } => PathSpec::Points { points: points(list), bend: bend.0 },
            PathKey::Smooth { points: list } => PathSpec::Smooth { points: points(list) },
            PathKey::Helix { radius, pitch, turns } => {
                PathSpec::Helix { radius: radius.0, pitch: pitch.0, turns: turns.0 }
            }
        }
    }
}

impl SectionKey {
    pub fn section(&self) -> Section {
        Section { z: self.z.0, outline: self.outline.outline() }
    }
}
