//! Paints a lantern built from boxes with its own concept sheet (examples/referencia/linterna.png)
//! and checks the paint lands where the art puts it: yellow glass, brown base, guesses only on the
//! undrawn back and left sides, nothing from the roof drawing on the base's bottom.

use cincel_kernel::{BoxSpec, translate};
use cincel_reference::art_pick::parse_pick;
use cincel_reference::calibration::KnownLength;
use cincel_reference::pick_masks::view_assignments;
use cincel_reference::segment::Rgba;
use cincel_reference::sheet::{Sheet, load};
use cincel_reference::source::read_image;
use cincel_render::View;
use cincel_scene::{Material, Scene};
use cincel_texture::{ArtView, Projector, Source, bake, palette, vertex_colors};

const ART: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/referencia/linterna.png");
/// Part boxes as the spec measures them on this sheet: (name, size, center).
const PARTS: [(&str, [f64; 3], [f64; 3]); 3] = [
    ("base", [80.0, 80.0, 10.3], [0.0, 0.0, 5.15]),
    ("glass", [60.0, 60.0, 69.0], [0.0, 0.0, 44.8]),
    ("roof", [76.0, 76.0, 25.7], [0.0, 0.0, 92.0]),
];
const CELLS: [(&str, &str); 3] = [("base", "C8"), ("glass", "C5"), ("roof", "C3")];

fn sheet() -> Sheet {
    let source = read_image(std::path::Path::new(ART)).unwrap();
    let image = Rgba { width: source.width, height: source.height, pixels: &source.pixels };
    let views = [Some(View::Front), Some(View::Right), Some(View::Top)];
    load(&image, &views, KnownLength { view: View::Front, axis: 0, length: 80.0 }).unwrap()
}

fn lantern() -> Scene {
    let parts = PARTS
        .iter()
        .map(|(name, size, center)| {
            let solid = translate(&BoxSpec { size: *size }.build(name).unwrap(), *center).unwrap();
            solid.to_part(name, Material::default())
        })
        .collect();
    Scene { units: Default::default(), parts }
}

fn art_views(sheet: &Sheet) -> Vec<ArtView> {
    [View::Front, View::Right, View::Top]
        .into_iter()
        .map(|view| {
            let reference = sheet.view(view).unwrap();
            // Parts are assigned in the side views only, as an agent usually does.
            let picks = if view == View::Top {
                Vec::new()
            } else {
                CELLS.iter().map(|(part, cell)| (part.to_string(), parse_pick(reference, &[cell]).unwrap())).collect()
            };
            ArtView::new(sheet, view, &view_assignments(sheet, reference, &picks).unwrap()).unwrap()
        })
        .collect()
}

fn is_yellow([red, green, blue]: [f32; 3]) -> bool {
    red > 0.75 && green > 0.6 && blue < 0.5
}

fn is_brown([red, green, blue]: [f32; 3]) -> bool {
    red < 0.55 && red > green && green > blue
}

#[test]
fn the_art_paints_each_part_with_its_own_colors() {
    let scene = lantern();
    let sheet = sheet();
    let projector = Projector::new(&scene, art_views(&sheet));
    // Middle of the glass's front face, and of the base's front edge.
    let (glass, source) = projector.color("glass", [0.0, -30.0, 44.8], [0.0, -1.0, 0.0]);
    assert!(is_yellow(glass.unwrap()) && source == Source::Drawn, "{glass:?} {source:?}");
    let (base, _) = projector.color("base", [0.0, -40.0, 5.0], [0.0, -1.0, 0.0]);
    assert!(is_brown(base.unwrap()), "{base:?}");
    // The back is not drawn: its paint is the front's, marked as a guess.
    let (back, source) = projector.color("glass", [0.0, 30.0, 44.8], [0.0, 1.0, 0.0]);
    assert!(is_yellow(back.unwrap()) && source == Source::Borrowed, "{back:?} {source:?}");
    // The top drawing shows the roof; the base's bottom must not copy it (base is not assigned there).
    let (bottom, source) = projector.color("base", [20.0, 20.0, 0.0], [0.0, 0.0, -1.0]);
    assert_eq!((bottom, source), (None, Source::Hidden));
    // Where the glass meets the base, no view can see: part color.
    let (inside, source) = projector.color("glass", [0.0, 0.0, 10.3], [0.0, 0.0, -1.0]);
    assert_eq!((inside, source), (None, Source::Hidden));
}

#[test]
fn baked_texture_and_vertex_colors_cover_every_triangle() {
    let scene = lantern();
    let projector = Projector::new(&scene, art_views(&sheet()));
    let baked = bake(&scene, &projector, Some(256));
    assert_eq!(baked.resolution, 256);
    assert_eq!(baked.paint.textures[0].rgba.len(), 256 * 256 * 4);
    for (part, paint) in scene.parts.iter().zip(&baked.paint.parts) {
        assert_eq!(paint.corner_uvs.len(), part.mesh.triangles.len());
    }
    // Back and left are about a third of what shows; the rest is drawn.
    let borrowed = baked.sources.borrowed_share();
    assert!((0.2..0.45).contains(&borrowed), "borrowed {borrowed}");
    let (colors, _) = vertex_colors(&scene, &projector);
    assert!(
        colors
            .parts
            .iter()
            .zip(&scene.parts)
            .all(|(paint, part)| paint.corner_colors.len() == part.mesh.triangles.len())
    );
}

#[test]
fn palette_gives_each_color_one_cell_and_points_parts_at_its_middle() {
    let mut scene = lantern();
    scene.parts[0].material.base_color = [1.0, 0.0, 0.0, 1.0];
    scene.parts[2].material.base_color = [1.0, 0.0, 0.0, 0.5];
    let paint = palette(&scene);
    let texture = &paint.textures[0];
    assert!(texture.is_pixel_art && texture.width == 16, "{}", texture.width);
    // Red and the default gray: base and roof share red (alpha stays in the material).
    assert_eq!(paint.parts[0].corner_uvs[0], paint.parts[2].corner_uvs[0]);
    assert_ne!(paint.parts[0].corner_uvs[0], paint.parts[1].corner_uvs[0]);
    let [u, v] = paint.parts[0].corner_uvs[0][0];
    let (column, row) = ((u * 16.0) as usize, ((1.0 - v) * 16.0) as usize);
    assert_eq!(&texture.rgba[(row * 16 + column) * 4..][..4], &[255, 0, 0, 255]);
}
