//! End to end: draw a reference sheet from a known model, load it, then compare models against it.

use cincel_kernel::{BoxSpec, translate};
use cincel_reference::calibration::KnownLength;
use cincel_reference::compare::compare_view;
use cincel_reference::mask::Mask;
use cincel_reference::part_compare::PartAssignment;
use cincel_reference::part_spec::measure_parts;
use cincel_reference::picture::comparison::comparison_picture;
use cincel_reference::picture::sheet::grid_picture;
use cincel_reference::ruler::measure;
use cincel_reference::segment::Rgba;
use cincel_reference::sheet::{Sheet, load};
use cincel_render::{Framing, Overlays, RenderOptions, View, render};
use cincel_scene::{Material, Scene};

const BODY: [f64; 3] = [100.0, 40.0, 60.0];

/// A body with a post on top, off-center along +X so mirrored views would be caught.
fn model(post_height: f64) -> Scene {
    model_with_post_at(post_height, 0.0)
}

fn model_with_post_at(post_height: f64, post_y: f64) -> Scene {
    let body = translate(&BoxSpec { size: BODY }.build("body").unwrap(), [0.0, 0.0, BODY[2] / 2.0]).unwrap();
    let post = BoxSpec { size: [10.0, 10.0, post_height] }.build("post").unwrap();
    let post = translate(&post, [30.0, post_y, BODY[2] + post_height / 2.0]).unwrap();
    Scene {
        units: Default::default(),
        parts: vec![body.to_part("body", Material::default()), post.to_part("post", Material::default())],
    }
}

/// Gray shapes inked with the model's own outlines on white, one per view, the way concept art
/// sheets look.
fn sheet_pixels(scene: &Scene) -> (usize, usize, Vec<u8>) {
    let height = BODY[2] + 30.0;
    let options = RenderOptions {
        views: vec![View::Front, View::Right, View::Top],
        view_size_px: 300,
        framing: Framing::Calibrated { pixels_per_unit: 2.0, center: [0.0, 0.0, height / 2.0] },
        overlays: Overlays { axes: false, scale_bar: false, view_label: false, part_labels: false },
        highlight_part: None,
    };
    let image = render(scene, &options).unwrap();
    let pixels = image
        .part_ids
        .iter()
        .zip(&image.outlines)
        .flat_map(|(id, outline)| match (*id, *outline) {
            (0, _) => [255, 255, 255, 255],
            (_, 2) => [25, 25, 25, 255],
            _ => [150, 150, 150, 255],
        })
        .collect();
    (image.width as usize, image.height as usize, pixels)
}

fn reference_sheet() -> Sheet {
    let (width, height, pixels) = sheet_pixels(&model(30.0));
    let views = [Some(View::Front), Some(View::Right), Some(View::Top)];
    load(&Rgba { width, height, pixels: &pixels }, &views, KnownLength { view: View::Front, axis: 0, length: 100.0 })
        .unwrap()
}

#[test]
fn one_measure_calibrates_the_whole_sheet() {
    let sheet = reference_sheet();
    let size = sheet.size.map(Option::unwrap);
    for (measured, expected) in size.iter().zip([100.0, 40.0, 90.0]) {
        assert!((measured - expected).abs() < 1.0, "size {size:?}");
    }
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
}

#[test]
fn the_ruler_reads_the_post_off_the_art() {
    let sheet = reference_sheet();
    let front = sheet.view(View::Front).unwrap();
    let report = measure(&sheet, front, Some("G1:H2")).unwrap();
    assert!(report.contains("x 25..35 (10)"), "{report}");
    // Rows 1–2 of a 12.5 mm grid reach down to z 65; the post continues into row 3.
    assert!(report.contains("z 65..90 (25)"), "{report}");
}

#[test]
fn the_same_model_matches_its_own_art() {
    let sheet = reference_sheet();
    let scene = model(30.0);
    for view in [View::Front, View::Right, View::Top] {
        let comparison = compare_view(&sheet, view, &scene, &[]).unwrap();
        let report = comparison.report(&scene);
        assert!(comparison.metrics.iou > 0.97, "{report}");
        assert!(!report.contains("fix:") && !report.contains("outside"), "{report}");
    }
}

#[test]
fn a_too_tall_post_is_named_with_its_cells() {
    let sheet = reference_sheet();
    let scene = model(50.0);
    let report = compare_view(&sheet, View::Front, &scene, &[]).unwrap().report(&scene);
    save_pictures(&sheet, &scene);
    assert!(report.contains("(post)"), "{report}");
    assert!(report.contains("outside art: post"), "{report}");
    assert!(report.contains("z 110 vs art 90"), "{report}");
}

#[test]
fn inner_lines_are_matched_and_moved_ones_are_named() {
    let sheet = reference_sheet();
    let same = compare_view(&sheet, View::Top, &model(30.0), &[]).unwrap();
    let lines = same.lines.as_ref().expect("the top view has the post's outline inside the body");
    assert!(lines.art_matched > 0.95 && lines.model_matched > 0.95, "{}", lines.line("mm"));
    // Moved 12 mm sideways the post stays inside the body's top silhouette: only lines show it.
    let moved = compare_view(&sheet, View::Top, &model_with_post_at(30.0, 12.0), &[]).unwrap();
    assert!(moved.metrics.iou > 0.97);
    let report = moved.lines.as_ref().unwrap().line("mm");
    assert!(report.contains("missing") && report.contains("extra"), "{report}");
}

/// The smallest painted region of a view: the post, in this sheet.
fn smallest_region(sheet: &Sheet, view: View) -> Mask {
    let regions = &sheet.view(view).unwrap().regions;
    let area = |label: u32| regions.labels.iter().filter(|value| **value == label).count();
    regions.mask_of(&[(1..=regions.count).min_by_key(|label| area(*label)).unwrap()])
}

#[test]
fn the_spec_joins_views_into_the_post_box() {
    let sheet = reference_sheet();
    let assignments: Vec<(View, Vec<PartAssignment>)> = [View::Front, View::Top]
        .map(|view| (view, vec![PartAssignment { part: "post".into(), mask: smallest_region(&sheet, view) }]))
        .into();
    let measured = measure_parts(&sheet, &assignments).unwrap();
    let post = measured.spec["post"];
    let expected = [(25.0, 35.0), (-5.0, 5.0), (60.0, 90.0)];
    for (axis, (low, high)) in expected.into_iter().enumerate() {
        let (min, max) = (post.min[axis].unwrap(), post.max[axis].unwrap());
        assert!((min - low).abs() < 1.5 && (max - high).abs() < 1.5, "axis {axis}: {min}..{max}, want {low}..{high}");
    }
    assert!(measured.warnings.is_empty(), "{:?}", measured.warnings);
}

/// Writes the pictures next to the test binary's target folder when CINCEL_SAVE_PICTURES is set,
/// so a person can look at them.
fn save_pictures(sheet: &Sheet, scene: &Scene) {
    let Ok(folder) = std::env::var("CINCEL_SAVE_PICTURES") else { return };
    let comparisons: Vec<_> =
        [View::Front, View::Right, View::Top].map(|view| compare_view(sheet, view, scene, &[]).unwrap()).into();
    let pictures = [
        ("reference_grid.png", grid_picture(sheet).unwrap()),
        ("reference_compare.png", comparison_picture(sheet, &comparisons).unwrap()),
    ];
    for (name, picture) in pictures {
        std::fs::write(std::path::Path::new(&folder).join(name), picture.encode_png().unwrap()).unwrap();
    }
}

#[test]
fn picks_read_regions_points_and_boxes() {
    use cincel_reference::art_pick::{ArtPick, parse_pick};
    let sheet = reference_sheet();
    let front = sheet.view(View::Front).unwrap();
    assert_eq!(parse_pick(front, &["1", "#2"]).unwrap(), ArtPick::Regions(vec![1, 2]));
    let cell = front.grid.cell_px;
    let ArtPick::Cells(prompt) = parse_pick(front, &["b2:c3", "-C2"]).unwrap() else { panic!("cells give cells") };
    let area = prompt.area.unwrap();
    assert!((area[0] - cell).abs() < 1.0 && (area[3] - 3.0 * cell).abs() < 1.0, "{area:?}");
    assert_eq!(prompt.points.len(), 1);
    assert!(!prompt.points[0].include && (prompt.points[0].at[0] - 2.5 * cell).abs() < 1.0);
    for wrong in [&["1", "E3"][..], &["-C2"], &["A1:B2", "C1:D2"], &["-A1:B2"], &[]] {
        assert!(parse_pick(front, wrong).is_err(), "{wrong:?} should be refused");
    }
}

#[test]
fn cells_split_same_colored_parts_like_their_regions() {
    use cincel_reference::art_pick::parse_pick;
    use cincel_reference::pick_masks::view_assignments;
    let sheet = reference_sheet();
    let front = sheet.view(View::Front).unwrap();
    // Body and post share one gray; only the ink line between them tells them apart.
    let picks = [("post", &["G1"][..]), ("body", &["D5"][..])]
        .map(|(part, words)| (part.to_string(), parse_pick(front, words).unwrap()));
    let assignments = view_assignments(&sheet, front, &picks).unwrap();
    let post = assignments[0].mask.bounds().unwrap();
    let expected = smallest_region(&sheet, View::Front).bounds().unwrap();
    for (got, want) in [
        (post.left, expected.left),
        (post.right, expected.right),
        (post.top, expected.top),
        (post.bottom, expected.bottom),
    ] {
        assert!(got.abs_diff(want) <= 3, "post {post:?} vs region {expected:?}");
    }
    let body = assignments[1].mask.count();
    assert!(body > 10 * assignments[0].mask.count(), "the body keeps the rest");
    let off_drawing = parse_pick(front, &["H1"]); // right of the post, above the body
    assert!(off_drawing.is_err() || view_assignments(&sheet, front, &[("x".into(), off_drawing.unwrap())]).is_err());
}
