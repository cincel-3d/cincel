//! Assembles the glTF JSON document and its binary buffer. Each part becomes one node, one mesh and one
//! primitive; further content (LOD levels, collision nodes, textures) is added through the same builder.

use crate::ExportError;
use crate::binary_buffer::BinaryBuffer;
use crate::gltf_accessors::{
    push_colors, push_normals, push_positions, push_texture_coordinates, push_triangle_indices,
};
use crate::gltf_images::TextureTable;
use crate::gltf_materials::{MaterialTable, Paint};
use crate::gltf_physics::{BodyPart, PhysicsTable};
use crate::lod::{levels, screen_coverage};
use crate::part_primitive::{FaceSpan, PrimitiveGeometry, primitive_geometry};
use crate::split::split;
use cincel_scene::{BodyMotion, Part, PartCollider, PartPaint, Texture};
use gltf_json as json;
use json::mesh::{Mode, Primitive, Semantic};
use json::validation::{Checked::Valid, USize64};
use std::collections::BTreeMap;

const GLTF_VERSION: &str = "2.0";
/// Top-level key under which Cincel stores its own data in glTF `extras`.
const EXTRAS_NAMESPACE: &str = "cincel";
/// Vendor extension (Microsoft, read by Babylon.js and UnityGLTF) linking a node to lower levels of
/// detail; loaders without it show the full mesh and skip the rest.
const LOD_EXTENSION: &str = "MSFT_lod";
const LOD_COVERAGE_EXTRA: &str = "MSFT_screencoverage";

/// A complete glTF asset: the JSON document and the bytes of its single binary buffer.
pub(crate) struct GltfDocument {
    pub root: json::Root,
    pub binary: Vec<u8>,
}

/// Accumulates parts into one glTF scene.
pub(crate) struct DocumentBuilder {
    root: json::Root,
    buffer: BinaryBuffer,
    materials: MaterialTable,
    textures: TextureTable,
    physics: PhysicsTable,
    scene_nodes: Vec<json::Index<json::Node>>,
}

/// What goes on a part besides its own mesh; everything must already be validated.
pub(crate) struct PartExtras<'a> {
    pub paint: Option<(&'a PartPaint, &'a [Texture])>,
    /// Shares of the part's triangles for lower levels of detail; empty for none.
    pub lod_ratios: &'a [f32],
    pub collider: Option<(&'a PartCollider, BodyMotion)>,
    /// Most triangles one primitive may hold; bigger meshes are split into several primitives.
    pub triangle_limit: Option<usize>,
}

impl DocumentBuilder {
    pub fn new(generator: String) -> Self {
        let asset = json::Asset { generator: Some(generator), version: GLTF_VERSION.to_owned(), ..Default::default() };
        Self {
            root: json::Root { asset, ..Default::default() },
            buffer: BinaryBuffer::default(),
            materials: MaterialTable::default(),
            textures: TextureTable::default(),
            physics: PhysicsTable::default(),
            scene_nodes: Vec::new(),
        }
    }

    /// Adds `part` as a root node named exactly like the part, with its paint, levels of detail and
    /// collider. Returns the triangle count of each level, full mesh first.
    pub fn add_part(
        &mut self,
        part: &Part,
        extras: &PartExtras,
        meters_per_unit: f64,
    ) -> Result<Vec<usize>, ExportError> {
        let paint = extras.paint;
        let geometry = primitive_geometry(part, paint.map(|(part_paint, _)| part_paint), meters_per_unit);
        let texture = match paint {
            Some((PartPaint { texture: Some(index), .. }, textures)) => {
                Some(self.textures.index_for(&mut self.root, &mut self.buffer, textures, *index)?)
            }
            _ => None,
        };
        let look = Paint { texture, has_vertex_colors: !geometry.colors.is_empty() };
        let visual = self.push_mesh_node(part, &part.name, &geometry, look, extras.triangle_limit)?;
        let node = match extras.collider {
            Some((collider, motion)) => {
                let body = self.body_around(part, visual);
                self.physics.add_part(&mut self.root, &mut self.buffer, &body, collider, motion, meters_per_unit)?;
                body.node
            }
            None => visual,
        };
        self.scene_nodes.push(node);
        let lower = levels(&geometry, extras.lod_ratios);
        let mut counts = vec![geometry.triangles.len()];
        if lower.is_empty() {
            return Ok(counts);
        }
        let mut ids = Vec::with_capacity(lower.len());
        for (index, level) in lower.iter().enumerate() {
            // Lower levels stay out of the scene's node list: only MSFT_lod reaches them.
            let name = format!("{}_LOD{}", part.name, index + 1);
            ids.push(self.push_mesh_node(part, &name, &level.geometry, look, extras.triangle_limit)?.value());
            counts.push(level.geometry.triangles.len());
        }
        // MSFT_lod belongs to the node that draws the full mesh.
        self.link_levels(visual, &ids, &screen_coverage(&lower))?;
        Ok(counts)
    }

    /// A node named exactly like the part, to become its physics body, holding the part's mesh node
    /// (renamed `<part>_mesh`) as a child. Godot builds no mesh for a node that an extension turns
    /// into a body, so the body and the mesh it moves must be separate nodes.
    fn body_around<'a>(&mut self, part: &'a Part, visual: json::Index<json::Node>) -> BodyPart<'a> {
        let visual_node = &mut self.root.nodes[visual.value()];
        visual_node.name = Some(format!("{}_mesh", part.name));
        let mesh = visual_node.mesh.expect("mesh nodes hold their mesh");
        let node = self.root.push(json::Node {
            name: Some(part.name.clone()),
            children: Some(vec![visual]),
            ..Default::default()
        });
        BodyPart { name: &part.name, node, mesh }
    }

    /// One node and mesh for `geometry`, as one primitive per chunk when it exceeds `triangle_limit`.
    fn push_mesh_node(
        &mut self,
        part: &Part,
        name: &str,
        geometry: &PrimitiveGeometry,
        look: Paint,
        triangle_limit: Option<usize>,
    ) -> Result<json::Index<json::Node>, ExportError> {
        let chunks = match triangle_limit {
            Some(limit) => split(geometry.clone(), limit),
            None => vec![geometry.clone()],
        };
        let primitives =
            chunks.iter().map(|chunk| self.push_primitive(part, chunk, look)).collect::<Result<Vec<_>, _>>()?;
        let mesh = self.root.push(json::Mesh {
            extensions: None,
            extras: None,
            name: Some(name.to_owned()),
            primitives,
            weights: None,
        });
        Ok(self.root.push(json::Node { mesh: Some(mesh), name: Some(name.to_owned()), ..Default::default() }))
    }

    fn link_levels(
        &mut self,
        node: json::Index<json::Node>,
        ids: &[usize],
        coverage: &[f32],
    ) -> Result<(), ExportError> {
        let mut extension = json::extensions::scene::Node::default();
        extension.others.insert(LOD_EXTENSION.to_owned(), serde_json::json!({ "ids": ids }));
        let extras = raw_json(&serde_json::json!({ LOD_COVERAGE_EXTRA: coverage }))?;
        let target = &mut self.root.nodes[node.value()];
        target.extensions.get_or_insert_with(Default::default).others.extend(extension.others);
        target.extras = Some(extras);
        if !self.root.extensions_used.iter().any(|name| name == LOD_EXTENSION) {
            self.root.extensions_used.push(LOD_EXTENSION.to_owned());
        }
        Ok(())
    }

    /// Closes the document: declares the binary buffer and the default scene holding every part node.
    pub fn finish(mut self) -> GltfDocument {
        std::mem::take(&mut self.physics).finish(&mut self.root);
        let binary = self.buffer.into_bytes();
        self.root.push(json::Buffer {
            byte_length: USize64::from(binary.len()),
            name: None,
            // A GLB's first buffer has no URI: its bytes are the BIN chunk.
            uri: None,
            extensions: None,
            extras: None,
        });
        let scene = self.root.push(json::Scene { extensions: None, extras: None, name: None, nodes: self.scene_nodes });
        self.root.scene = Some(scene);
        GltfDocument { root: self.root, binary }
    }

    fn push_primitive(
        &mut self,
        part: &Part,
        geometry: &PrimitiveGeometry,
        paint: Paint,
    ) -> Result<Primitive, ExportError> {
        let positions = push_positions(&mut self.root, &mut self.buffer, &geometry.positions);
        let normals = push_normals(&mut self.root, &mut self.buffer, &geometry.normals);
        let vertex_count = geometry.positions.len();
        let indices = push_triangle_indices(&mut self.root, &mut self.buffer, &geometry.triangles, vertex_count);
        let mut attributes =
            BTreeMap::from([(Valid(Semantic::Positions), positions), (Valid(Semantic::Normals), normals)]);
        if !geometry.texture_coordinates.is_empty() {
            let accessor = push_texture_coordinates(&mut self.root, &mut self.buffer, &geometry.texture_coordinates);
            attributes.insert(Valid(Semantic::TexCoords(0)), accessor);
        }
        if !geometry.colors.is_empty() {
            attributes
                .insert(Valid(Semantic::Colors(0)), push_colors(&mut self.root, &mut self.buffer, &geometry.colors));
        }
        Ok(Primitive {
            attributes,
            extensions: None,
            extras: face_span_extras(&geometry.face_spans)?,
            indices: Some(indices),
            material: Some(self.materials.index_for(&mut self.root, &part.material, paint)),
            mode: Valid(Mode::Triangles),
            targets: None,
        })
    }
}

/// Face groups as primitive extras, `{"cincel":{"faces":[{"label","firstTriangle","triangleCount"}]}}`,
/// so tools and engine scripts can find a labeled region (such as `hole.wall`) inside the index buffer.
fn face_span_extras(spans: &[FaceSpan]) -> Result<json::Extras, ExportError> {
    if spans.is_empty() {
        return Ok(None);
    }
    let faces: Vec<serde_json::Value> = spans
        .iter()
        .map(|span| {
            serde_json::json!({
                "label": span.label,
                "firstTriangle": span.first_triangle,
                "triangleCount": span.triangle_count,
            })
        })
        .collect();
    Ok(Some(raw_json(&serde_json::json!({ EXTRAS_NAMESPACE: { "faces": faces } }))?))
}

fn raw_json(value: &serde_json::Value) -> Result<Box<serde_json::value::RawValue>, ExportError> {
    serde_json::value::to_raw_value(value)
        .map_err(|error| ExportError::JsonSerialization { message: error.to_string() })
}
