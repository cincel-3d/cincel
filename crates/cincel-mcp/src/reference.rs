//! The reference desk: open concept art, name its views with one real length, read sizes off it
//! by grid cell, and compare the model against it.

use crate::reference_setup::{ReferenceSetup, assignments_for, parse_parts, read_setup, setup_path, write_setup};
use crate::spec_file::{spec_path, write_spec};
use cincel_reference::calibration::KnownLength;
use cincel_reference::compare::{compare_view, view_name};
use cincel_reference::part_spec::{MeasuredSpec, measure_parts, spec_line};
use cincel_reference::picture::comparison::comparison_picture;
use cincel_reference::picture::sheet::{detection_picture, grid_picture};
use cincel_reference::plane::{AXIS_NAMES, parse_axis, parse_view};
use cincel_reference::ruler::{measure, number};
use cincel_reference::segment::{Rgba, background_is_easy};
use cincel_reference::sheet::{Sheet, detect, load};
use cincel_reference::source::{SourceImage, read_image};
use cincel_scene::{Scene, Spec};
use cincel_texture::ArtView;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Text for the agent plus an optional PNG.
pub type Answer = (String, Option<Vec<u8>>);

#[derive(Default)]
pub struct ReferenceDesk {
    opened: Option<(PathBuf, SourceImage)>,
    sheet: Option<Sheet>,
    setup: ReferenceSetup,
    /// Part boxes measured from the assigned regions; empty until parts are assigned.
    measured: Option<MeasuredSpec>,
}

impl ReferenceDesk {
    /// Opens art, then restores a saved setup when there is one, else shows the drawings numbered.
    /// The background is removed by its color, so art should sit on plain paper or transparency.
    pub fn open(&mut self, path: &Path) -> Result<Answer, String> {
        let saved = read_setup(path)?;
        self.sheet = None;
        self.opened = None;
        self.measured = None;
        let source = read_image(path)?;
        let note = background_note(&source);
        self.opened = Some((path.to_path_buf(), source));
        if let Some(saved) = saved {
            // Parts first: calibrate rewrites the setup file and must keep them.
            self.setup.parts = saved.parts;
            let (text, picture) =
                self.calibrate(&saved.views, &saved.known).map_err(|error| format!("{note}{error}"))?;
            let restored = format!(
                "{note}restored from {}: {} part assignments\n{text}",
                setup_path(path).display(),
                self.setup.parts.len()
            );
            return Ok((restored, picture));
        }
        let (_, source) = self.opened.as_ref().ok_or("art was just opened")?;
        let detection = detect(&rgba(source));
        if detection.regions.is_empty() {
            return Err("no drawing found: the image looks empty or all background".into());
        }
        let sizes: Vec<String> = detection
            .regions
            .iter()
            .enumerate()
            .map(|(index, region)| format!("#{} {}x{}px", index + 1, region.width(), region.height()))
            .collect();
        let picture = detection_picture(source.width, source.height, &source.pixels, &detection)?;
        let text = format!(
            "{note}{} drawings (numbered in the picture): {}\nnext: reference with views (one per drawing in order: front, back, left, right, top, bottom or skip) and known (one real length, e.g. \"front x 120\")",
            sizes.len(),
            sizes.join(", ")
        );
        Ok((text, Some(picture.encode_png()?)))
    }

    /// Names the opened drawings, calibrates them with one known length and saves the setup.
    pub fn calibrate(&mut self, views: &[String], known: &str) -> Result<Answer, String> {
        let (path, source) = self.opened.as_ref().ok_or("open the art first: reference with path")?;
        let parsed = views
            .iter()
            .map(|name| if name.eq_ignore_ascii_case("skip") { Ok(None) } else { parse_view(name).map(Some) })
            .collect::<Result<Vec<_>, String>>()?;
        let sheet = load(&rgba(source), &parsed, parse_known(known)?)?;
        let picture = grid_picture(&sheet)?;
        let text = describe(&sheet);
        self.setup = ReferenceSetup {
            views: views.to_vec(),
            known: known.to_string(),
            parts: std::mem::take(&mut self.setup.parts),
        };
        write_setup(path, &self.setup)?;
        self.sheet = Some(sheet);
        let spec_lines = self.refresh_spec()?;
        let text = if spec_lines.is_empty() { text } else { format!("{text}\n{}", spec_lines.join("\n")) };
        Ok((text, Some(picture.encode_png()?)))
    }

    /// Assigns art to parts by regions ("roof": "front 3, right 3") or cells ("blade": "front E3
    /// -E5"); an empty value removes a part. Nothing changes unless every part reads well.
    pub fn assign(&mut self, parts: &BTreeMap<String, String>) -> Result<String, String> {
        let sheet = self.loaded()?;
        let mut candidate = self.setup.clone();
        for (part, text) in parts {
            if text.trim().is_empty() {
                candidate.parts.remove(part);
            } else {
                parse_parts(sheet, part, text)?;
                candidate.parts.insert(part.clone(), text.trim().to_string());
            }
        }
        for view in &sheet.views {
            assignments_for(sheet, &candidate, view.view)?;
        }
        self.setup = candidate;
        let (path, _) = self.opened.as_ref().ok_or("open the art first: reference with path")?;
        write_setup(path, &self.setup)?;
        let listed: Vec<String> = self.setup.parts.iter().map(|(part, text)| format!("{part} ({text})")).collect();
        let spec_lines = self.refresh_spec()?;
        Ok(format!(
            "parts: {}\n{}\nblock out with spec(\"part\") (size, center, min, max); run with compare to check each part",
            listed.join("; "),
            spec_lines.join("\n")
        ))
    }

    /// Part boxes for scripts' `spec()`; empty before parts are assigned.
    pub fn spec(&self) -> Spec {
        self.measured.as_ref().map(|measured| measured.spec.clone()).unwrap_or_default()
    }

    /// Measures every assigned part, saves `<art>.spec.json` and describes it in a few lines.
    fn refresh_spec(&mut self) -> Result<Vec<String>, String> {
        let (path, _) = self.opened.as_ref().ok_or("open the art first: reference with path")?;
        let sheet = self.sheet.as_ref().ok_or("calibrate the art first: views and known")?;
        if self.setup.parts.is_empty() {
            self.measured = None;
            return Ok(Vec::new());
        }
        let assignments = sheet
            .views
            .iter()
            .map(|view| Ok((view.view, assignments_for(sheet, &self.setup, view.view)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let measured = measure_parts(sheet, &assignments)?;
        write_spec(path, "mm", &measured)?;
        let mut lines = vec![format!("spec (saved to {}):", spec_path(path).display())];
        lines.extend(measured.spec.iter().map(|(part, spec)| format!("  {}", spec_line(part, spec))));
        lines.extend(measured.warnings.iter().map(|warning| format!("  warning: {warning}")));
        self.measured = Some(measured);
        Ok(lines)
    }

    /// Sizes of the drawn silhouette in cell ranges such as "front E3:H4" or "top" (whole view).
    pub fn measure(&self, requests: &[String]) -> Result<String, String> {
        let sheet = self.loaded()?;
        let lines = requests
            .iter()
            .map(|request| {
                let mut words = request.split_whitespace();
                let view = parse_view(words.next().ok_or("empty measure request; use \"front E3:H4\"")?)?;
                let line = measure(sheet, sheet.view(view)?, words.next())?;
                Ok(format!("{} {line}", view_name(view)))
            })
            .collect::<Result<Vec<String>, String>>()?;
        Ok(lines.join("\n"))
    }

    /// Model against art in every reference view, and each assigned part against its regions.
    pub fn compare(&self, scene: &Scene) -> Result<Answer, String> {
        let sheet = self.loaded()?;
        if scene.parts.is_empty() {
            return Err("nothing to compare yet: run a script first".into());
        }
        // Views are independent; comparing them on separate threads cuts the wait to the slowest one.
        let setup = &self.setup;
        let comparisons = std::thread::scope(|scope| {
            let workers: Vec<_> = sheet
                .views
                .iter()
                .map(|view| {
                    scope.spawn(move || {
                        compare_view(sheet, view.view, scene, &assignments_for(sheet, setup, view.view)?)
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().unwrap_or_else(|_| Err("a view comparison crashed".into())))
                .collect::<Result<Vec<_>, String>>()
        })?;
        let text = comparisons.iter().map(|comparison| comparison.report(scene)).collect::<Vec<_>>().join("\n");
        let picture = comparison_picture(sheet, &comparisons)?;
        Ok((
            format!(
                "{text}\npicture: gray both, red model only, blue art only; lines dark: gray both, blue art only, red model only"
            ),
            Some(picture.encode_png()?),
        ))
    }

    /// Every calibrated view prepared for painting, with the parts assigned in it.
    pub fn art_views(&self) -> Result<Vec<ArtView>, String> {
        let sheet = self.loaded()?;
        sheet
            .views
            .iter()
            .map(|view| ArtView::new(sheet, view.view, &assignments_for(sheet, &self.setup, view.view)?))
            .collect()
    }

    fn loaded(&self) -> Result<&Sheet, String> {
        self.sheet
            .as_ref()
            .ok_or_else(|| "no calibrated reference: open art with path, then give views and known".to_string())
    }
}

fn rgba(source: &SourceImage) -> Rgba<'_> {
    Rgba { width: source.width, height: source.height, pixels: &source.pixels }
}

/// "front x 120": in the front view, the drawing is 120 units wide along X.
fn parse_known(text: &str) -> Result<KnownLength, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let [view, axis, length] = words.as_slice() else {
        return Err(format!("known `{text}` must be `<view> <axis> <length>`, e.g. \"front x 120\""));
    };
    let length: f64 = length.parse().map_err(|_| format!("known length `{length}` is not a number"))?;
    Ok(KnownLength { view: parse_view(view)?, axis: parse_axis(axis)?, length })
}

fn describe(sheet: &Sheet) -> String {
    let size: Vec<String> = sheet
        .size
        .iter()
        .enumerate()
        .filter_map(|(axis, size)| size.map(|size| format!("{} {}", AXIS_NAMES[axis], number(size))))
        .collect();
    let mut lines = vec![format!(
        "reference: {} views, object {} (frame: centered on x and y, bottom at z 0; build the model there)",
        sheet.views.len(),
        size.join(" ")
    )];
    lines.extend(sheet.views.iter().map(|view| {
        format!("{}: cell {}, regions #1-#{}", view_name(view.view), number(view.cell_size()), view.regions.count)
    }));
    lines.extend(sheet.warnings.iter().map(|warning| format!("warning: {warning}")));
    lines.push("next: measure cells (\"front E3:H4\") for sizes; assign parts to regions or cells (parts: {\"roof\": \"front 3, right 3\"} or {\"roof\": \"front C3\"}); run with compare".into());
    lines.join("\n")
}

/// A warning line when the background is not plain: color keying may then keep some of it.
fn background_note(source: &SourceImage) -> String {
    let image = Rgba { width: source.width, height: source.height, pixels: &source.pixels };
    if background_is_easy(&image) {
        return String::new();
    }
    "warning: the background is not plain paper or transparent, so parts of it may count as drawing; \
     check the numbered drawings, or use art on a plain background\n"
        .into()
}
