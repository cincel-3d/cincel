//! End-to-end checks of `render`: byte-identical repeats, view orientation read back from the
//! part-id buffer, and pixel-exact calibrated framing.

#[path = "../examples/scene_kit/mod.rs"]
mod scene_kit;

use cincel_render::{Framing, Overlays, RenderOptions, RenderedImage, View, render};
use cincel_scene::{Scene, Units};
use scene_kit::{PREVIEW_DETAIL, box_part, sample_scene};

/// Part id of the sample scene's post at the +X, +Y corner (index 4, ids count from 1).
const POST_ID: u16 = 5;
const NO_OVERLAYS: Overlays = Overlays { axes: false, scale_bar: false, view_label: false, part_labels: false };

fn single_view(view: View, view_size_px: u32, framing: Framing) -> RenderOptions {
    RenderOptions { views: vec![view], view_size_px, framing, overlays: NO_OVERLAYS, ..RenderOptions::default() }
}

/// Mean pixel position of `part` in a single-view image, as fractions of its width and height.
fn centroid(image: &RenderedImage, part: u16) -> [f64; 2] {
    let width = image.width as usize;
    let pixels: Vec<[f64; 2]> = (0..image.part_ids.len())
        .filter(|&index| image.part_ids[index] == part)
        .map(|index| [(index % width) as f64, (index / width) as f64])
        .collect();
    assert!(!pixels.is_empty(), "part {part} is not visible");
    let mean = |axis: usize| pixels.iter().map(|pixel| pixel[axis]).sum::<f64>() / pixels.len() as f64;
    [mean(0) / f64::from(image.width), mean(1) / f64::from(image.height)]
}

#[test]
fn repeated_renders_are_byte_identical() {
    let scene = sample_scene(PREVIEW_DETAIL);
    let highlighted = RenderOptions { highlight_part: Some("barrel".into()), ..RenderOptions::default() };
    for options in [RenderOptions::default(), highlighted] {
        let [first, second] = [0, 1].map(|_| render(&scene, &options).unwrap());
        assert!(first.rgba == second.rgba, "colors differ between runs");
        assert!(first.part_ids == second.part_ids, "part ids differ between runs");
        let bits = |image: &RenderedImage| image.depth.iter().map(|depth| depth.to_bits()).collect::<Vec<_>>();
        assert!(bits(&first) == bits(&second), "depths differ between runs");
    }
}

#[test]
fn views_show_the_post_where_its_corner_lies() {
    let scene = sample_scene(PREVIEW_DETAIL);
    let post_in =
        |view| centroid(&render(&scene, &single_view(view, 128, RenderOptions::default().framing)).unwrap(), POST_ID);
    // Front looks along +Y with +X to the right; Back looks along -Y, so +X is on the left.
    assert!(post_in(View::Front)[0] > 0.6);
    assert!(post_in(View::Back)[0] < 0.4);
    // Top looks down -Z with +X right and +Y up (toward the image top).
    let top = post_in(View::Top);
    assert!(top[0] > 0.6 && top[1] < 0.4, "{top:?}");
    // Right looks along -X with +Y to the right.
    assert!(post_in(View::Right)[0] > 0.6);
}

#[test]
fn calibrated_framing_is_pixel_exact() {
    let scene =
        Scene { units: Units::Millimeter, parts: vec![box_part("bar", [0.0, -1.0, -1.0], [4.0, 1.0, 1.0], [0.5; 3])] };
    let framing = Framing::Calibrated { pixels_per_unit: 10.0, center: [0.0, 0.0, 0.0] };
    let image = render(&scene, &single_view(View::Front, 64, framing)).unwrap();
    let row = |y: usize| &image.part_ids[y * 64..(y + 1) * 64];
    // The center maps to pixel 32, so x = 0..4 covers columns 32 onward (clipped at 63) and
    // z = -1..1 covers rows 22..42.
    let middle = row(32);
    assert_eq!(middle[31], 0);
    assert!(middle[32..].iter().all(|&part| part == 1));
    assert_eq!(row(21)[40], 0);
    assert_eq!(row(22)[40], 1);
    assert_eq!(row(41)[40], 1);
    assert_eq!(row(42)[40], 0);
}
