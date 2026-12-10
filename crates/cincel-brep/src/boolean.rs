//! Cut, fuse and intersect of B-rep shapes; a hole's wall keeps the name of the tool face that made it.

use crate::error::BrepError;
use crate::label::Naming;
use crate::workshop::{BrepShape, UNLIMITED, Workshop};
use arris::ops::{common, cut_many, fuse_many};
use arris::topo::Body;

impl Workshop {
    pub fn cut(&mut self, target: &BrepShape, tools: &[BrepShape]) -> Result<BrepShape, BrepError> {
        if tools.is_empty() {
            return Ok(target.clone());
        }
        let bodies: Vec<Body> = tools.iter().map(|tool| tool.body).collect();
        let result = cut_many(&mut self.model, target.body, &bodies, &UNLIMITED);
        let inputs: Vec<&BrepShape> = std::iter::once(target).chain(tools).collect();
        self.finish("cut", result, &inputs, &Naming::plain())
    }

    pub fn fuse(&mut self, shapes: &[BrepShape]) -> Result<BrepShape, BrepError> {
        match shapes {
            [] => Err(BrepError::InvalidParameter {
                operation: "fuse",
                parameter: "shapes",
                value: "0".into(),
                expected: "at least one shape",
            }),
            [single] => Ok(single.clone()),
            _ => {
                let bodies: Vec<Body> = shapes.iter().map(|shape| shape.body).collect();
                let result = fuse_many(&mut self.model, &bodies, &UNLIMITED);
                let inputs: Vec<&BrepShape> = shapes.iter().collect();
                self.finish("fuse", result, &inputs, &Naming::plain())
            }
        }
    }

    pub fn intersect(&mut self, first: &BrepShape, second: &BrepShape) -> Result<BrepShape, BrepError> {
        let result = common(&mut self.model, first.body, second.body, &UNLIMITED);
        self.finish("intersect", result, &[first, second], &Naming::plain())
    }
}
