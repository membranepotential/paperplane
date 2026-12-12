//! Snapshot tests: compare what the program shows with stored references.
//!
//! [`check`] compares two things of a [`Headless`] program:
//!
//! - **The text list** (`<name>.txt`): the window, every control with its
//!   place, and every piece of text with its place, size and colour, as
//!   [`describe`] writes them. It must match exactly. It needs no graphics
//!   adapter, so it also runs where the picture cannot be rendered. A label
//!   that vanishes, moves or changes colour fails here.
//! - **The picture** (`<name>.png`), rendered with the real renderer and
//!   stored at half size. Inside the paper surfaces of the interface (bars,
//!   panels, cards) every block of [`CELL`] by [`CELL`] pixels must match
//!   closely: there the picture is drawn by egui and differs between
//!   graphics adapters by rounding only. Everywhere else lies the 3D scene,
//!   which adapters shade a little differently; there the comparison allows
//!   small differences over the whole area.
//!
//! A screen keeps its references in its own folder:
//!
//! ```no_run
//! use paper_app::golden;
//! use paper_app::headless::Headless;
//!
//! let mut app = Headless::new(1280.0, 800.0);
//! app.click("step-shape")?;
//! golden::check("src/fold_stage/snapshots", "shape-desktop", &mut app);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Rewrite the references after an intended change:
//!
//! ```text
//! PAPERPLANE_UPDATE_SNAPSHOTS=1 cargo test -p paper-app
//! ```
//!
//! A failed comparison writes the new picture, a difference image and the
//! new text list to `target/snapshot-failures/`.

use std::fmt::Write as _;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use egui::Rect;
use paper_render::RgbaImage;

use crate::headless::{Headless, SnapshotError};

/// The environment variable that rewrites the references.
pub const UPDATE: &str = "PAPERPLANE_UPDATE_SNAPSHOTS";

/// References are stored at a quarter of the pixels: half the width and half
/// the height.
const SHRINK: u32 = 2;
/// The side of the blocks compared inside paper surfaces, in stored pixels.
pub const CELL: u32 = 8;
/// The mean difference per colour channel, 0 to 255, that a block inside a
/// paper surface may have. Measured on one machine, Vulkan and OpenGL
/// differ by less than 0.05 there; a missing hairline of the graph paper
/// changes its block by about 2, a missing letter by more than 10.
const CELL_TOLERANCE: f64 = 1.5;
/// Outside the paper surfaces: the mean difference per colour channel that
/// still passes.
const SCENE_MEAN_TOLERANCE: f64 = 2.0;
/// Outside the paper surfaces a pixel counts as changed if a channel
/// differs by more than this.
const SCENE_PIXEL_TOLERANCE: u8 = 48;
/// The share of changed pixels outside the paper surfaces that still passes.
const SCENE_CHANGED_TOLERANCE: f64 = 0.005;
/// How far inside a surface the strict comparison starts, in points: the
/// rounded corners and the first pixel row blend with the scene behind.
const SURFACE_MARGIN: f32 = 3.0;

/// Compares `app` with the references `<name>.txt` and `<name>.png` in
/// `folder`, a path inside this crate such as `src/gallery/snapshots`.
/// Panics with a description of the difference. Without a graphics adapter
/// it prints a SKIPPED line for the picture and compares the text list only.
#[track_caller]
pub fn check(folder: &str, name: &str, app: &mut Headless) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let update = std::env::var_os(UPDATE).is_some();
    let text_path = folder.join(format!("{name}.txt"));
    let picture_path = folder.join(format!("{name}.png"));
    if update {
        std::fs::create_dir_all(&folder).expect("the snapshot folder can be made");
    }

    // The picture first: rendering it also renders the gallery's pictures,
    // and the text list should describe the frame in the picture.
    let picture = match app.snapshot() {
        Ok(picture) => Some(shrink(&picture, SHRINK)),
        Err(SnapshotError::NoGpu(error)) => {
            println!("SKIPPED picture of snapshot {name}: no graphics adapter ({error})");
            None
        }
        Err(error) => panic!("snapshot {name}: {error}"),
    };
    let text = describe(app);
    if update {
        std::fs::write(&text_path, &text).expect("the snapshot folder is writable");
        if let Some(picture) = &picture {
            picture.save_png(&picture_path).expect("the snapshot folder is writable");
        }
        println!("updated {}", folder.join(name).display());
        return;
    }

    let mut problems = Vec::new();
    match std::fs::read_to_string(&text_path) {
        Ok(reference) => {
            if let Err(difference) = compare_text(&text, &reference) {
                std::fs::write(failure_folder().join(format!("{name}.txt")), &text).expect("target is writable");
                problems.push(format!("the text list differs from {}:\n{difference}", text_path.display()));
            }
        }
        Err(_) => problems.push(format!("no reference {}", text_path.display())),
    }
    if let Some(picture) = picture {
        println!("snapshot {name} rendered on {}", app.adapter().unwrap_or_default());
        match load(&picture_path) {
            Some(reference) => {
                let strict = strict_mask(app, &picture);
                if let Err(difference) = compare_pictures(&picture, &reference, &strict) {
                    let failures = failure_folder();
                    picture.save_png(&failures.join(format!("{name}.png"))).expect("target is writable");
                    if let Some(image) = difference.image {
                        image.save_png(&failures.join(format!("{name}-diff.png"))).expect("target is writable");
                    }
                    problems.push(format!(
                        "the picture differs from {}: {}",
                        picture_path.display(),
                        difference.summary
                    ));
                }
            }
            None => problems.push(format!("no reference {}", picture_path.display())),
        }
    }
    assert!(
        problems.is_empty(),
        "snapshot {name}: {}\nWhat the program shows now is in {}. If the change is intended, run with {UPDATE}=1.",
        problems.join("\n"),
        failure_folder().display()
    );
}

/// The window, the controls and the text of the last frame of `app`, one
/// per line: what [`check`] compares exactly.
pub fn describe(app: &Headless) -> String {
    let mut out = String::new();
    let [width, height] = app.pixel_size();
    let _ = writeln!(out, "window {width}x{height} pixels");
    let rect = |rect: Rect| format!("{:.1} {:.1} {:.1}x{:.1}", rect.left(), rect.top(), rect.width(), rect.height());
    for (id, control) in app.core().controls().iter() {
        let state = if control.enabled { "" } else { " disabled" };
        let _ = writeln!(out, "control {} at {}{state}", id.as_str(), rect(control.rect));
    }
    for shown in app.texts() {
        let [r, g, b, a] = shown.colour.to_srgba_unmultiplied();
        let _ = writeln!(
            out,
            "text {:?} at {:.1} {:.1} size {} {} colour #{r:02x}{g:02x}{b:02x}{a:02x}",
            shown.text, shown.pos.x, shown.pos.y, shown.size, shown.family
        );
    }
    out
}

/// Lines only one of the two lists has, the new ones marked `+` and the
/// reference's marked `-`.
pub fn compare_text(new: &str, reference: &str) -> Result<(), String> {
    if new == reference {
        return Ok(());
    }
    let missing = |from: &str, other: &str, mark: char| -> Vec<String> {
        let mut rest: Vec<&str> = other.lines().collect();
        let mut only = Vec::new();
        for line in from.lines() {
            match rest.iter().position(|candidate| *candidate == line) {
                Some(found) => drop(rest.swap_remove(found)),
                None => only.push(format!("{mark} {line}")),
            }
        }
        only
    };
    let mut lines = missing(reference, new, '-');
    lines.extend(missing(new, reference, '+'));
    if lines.is_empty() {
        lines.push("the same lines in another order".to_owned());
    }
    Err(lines.join("\n"))
}

/// How two pictures differ.
#[derive(Debug)]
pub struct Difference {
    pub summary: String,
    /// The reference dimmed, with the pixels that differ in red.
    pub image: Option<RgbaImage>,
}

/// Compares two pictures of the same size. `strict` says for each pixel,
/// row by row, whether it lies inside a paper surface.
pub fn compare_pictures(picture: &RgbaImage, reference: &RgbaImage, strict: &[bool]) -> Result<(), Difference> {
    let (width, height) = (picture.width(), picture.height());
    if (width, height) != (reference.width(), reference.height()) {
        let summary = format!("size {width}x{height} instead of {}x{}", reference.width(), reference.height());
        return Err(Difference { summary, image: None });
    }
    assert_eq!(strict.len(), (width * height) as usize, "one flag per pixel");
    let difference = |x: u32, y: u32| {
        let (a, b) = (picture.pixel(x, y), reference.pixel(x, y));
        [0, 1, 2].map(|channel| a[channel].abs_diff(b[channel]))
    };
    let mut marked = vec![false; strict.len()];

    // Paper surfaces, block by block. A block that reaches out of a surface
    // counts as scene.
    let mut bad_cells = Vec::new();
    let mut in_cell = vec![false; strict.len()];
    for top in (0..height).step_by(CELL as usize) {
        for left in (0..width).step_by(CELL as usize) {
            let pixels = || {
                (top..(top + CELL).min(height)).flat_map(move |y| (left..(left + CELL).min(width)).map(move |x| (x, y)))
            };
            if !pixels().all(|(x, y)| strict[(y * width + x) as usize]) {
                continue;
            }
            let total: u32 = pixels().flat_map(|(x, y)| difference(x, y)).map(u32::from).sum();
            let mean = f64::from(total) / (pixels().count() * 3) as f64;
            for (x, y) in pixels() {
                in_cell[(y * width + x) as usize] = true;
                marked[(y * width + x) as usize] = mean > CELL_TOLERANCE;
            }
            if mean > CELL_TOLERANCE {
                bad_cells.push((left, top, mean));
            }
        }
    }

    // The scene: everything else, as a whole.
    let (mut total, mut changed, mut count) = (0u64, 0usize, 0usize);
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) as usize;
            if in_cell[index] {
                continue;
            }
            let channels = difference(x, y);
            count += 1;
            total += channels.iter().map(|&channel| u64::from(channel)).sum::<u64>();
            if channels.into_iter().max().unwrap_or(0) > SCENE_PIXEL_TOLERANCE {
                changed += 1;
                marked[index] = true;
            }
        }
    }
    let mean = total as f64 / (count.max(1) * 3) as f64;
    let share = changed as f64 / count.max(1) as f64;

    let mut summary = Vec::new();
    if let Some(&(left, top, worst)) = bad_cells.iter().max_by(|a, b| a.2.total_cmp(&b.2)) {
        summary.push(format!(
            "{} blocks of the interface differ (at most {CELL_TOLERANCE} per channel allowed), most at {},{} of \
             the stored picture with {worst:.1}",
            bad_cells.len(),
            left,
            top
        ));
    }
    if mean > SCENE_MEAN_TOLERANCE || share > SCENE_CHANGED_TOLERANCE {
        summary.push(format!(
            "the scene differs by {mean:.2} per channel (at most {SCENE_MEAN_TOLERANCE}), {:.2} % of its pixels \
             changed (at most {:.2} %)",
            share * 100.0,
            SCENE_CHANGED_TOLERANCE * 100.0
        ));
    }
    if summary.is_empty() {
        return Ok(());
    }
    let image: Vec<u8> = reference
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(&marked)
        .flat_map(
            |(pixel, &marked)| if marked { [255, 0, 0, 255] } else { [pixel[0] / 3, pixel[1] / 3, pixel[2] / 3, 255] },
        )
        .collect();
    Err(Difference { summary: summary.join("; "), image: RgbaImage::new(width, height, image) })
}

/// For each pixel of the stored `picture` of `app`: whether it lies well
/// inside a paper surface and outside every rendered picture on it.
fn strict_mask(app: &Headless, picture: &RgbaImage) -> Vec<bool> {
    let registry = app.core().controls();
    let points_per_pixel = app.pixel_size()[0] as f32 / picture.width() as f32;
    // From stored pixels to points.
    let scale = points_per_pixel / app.pixels_per_point();
    let surfaces: Vec<Rect> = registry.surfaces().iter().map(|surface| surface.shrink(SURFACE_MARGIN)).collect();
    let pictures: Vec<Rect> = registry.pictures().iter().map(|picture| picture.expand(SURFACE_MARGIN)).collect();
    let mut mask = Vec::with_capacity((picture.width() * picture.height()) as usize);
    for y in 0..picture.height() {
        for x in 0..picture.width() {
            let at = egui::pos2((x as f32 + 0.5) * scale, (y as f32 + 0.5) * scale);
            let on_paper = surfaces.iter().any(|surface| surface.contains(at));
            mask.push(on_paper && !pictures.iter().any(|picture| picture.contains(at)));
        }
    }
    mask
}

/// Averages blocks of `factor` by `factor` pixels.
fn shrink(picture: &RgbaImage, factor: u32) -> RgbaImage {
    let (width, height) = (picture.width() / factor, picture.height() / factor);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0u32; 4];
            for dy in 0..factor {
                for dx in 0..factor {
                    let pixel = picture.pixel(x * factor + dx, y * factor + dy);
                    for (total, value) in sum.iter_mut().zip(pixel) {
                        *total += u32::from(value);
                    }
                }
            }
            pixels.extend(sum.map(|total| (total / (factor * factor)) as u8));
        }
    }
    RgbaImage::new(width, height, pixels).expect("the size matches the pixels")
}

/// Reads a reference picture. `None` if there is none.
pub fn load(path: &Path) -> Option<RgbaImage> {
    let bytes = std::fs::read(path).ok()?;
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().expect("a reference is a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a reference has a sane size")];
    let info = reader.next_frame(&mut pixels).expect("a reference decodes");
    assert_eq!(info.color_type, png::ColorType::Rgba, "{} is RGBA", path.display());
    pixels.truncate(info.buffer_size());
    RgbaImage::new(info.width, info.height, pixels)
}

fn failure_folder() -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshot-failures");
    std::fs::create_dir_all(&folder).expect("the target folder is writable");
    folder
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: [u8; 4] = [0xED, 0xF1, 0xE7, 0xFF];
    const INK: [u8; 4] = [0x1F, 0x2A, 0x2E, 0xFF];
    const SIZE: u32 = 128;

    /// A picture of paper with `paint` applied to each pixel.
    fn picture(paint: impl Fn(u32, u32) -> Option<[u8; 4]>) -> RgbaImage {
        let pixels = (0..SIZE * SIZE).flat_map(|i| paint(i % SIZE, i / SIZE).unwrap_or(PAPER)).collect();
        RgbaImage::new(SIZE, SIZE, pixels).expect("four bytes per pixel")
    }

    /// The left half is a paper surface, the right half the scene.
    fn left_half() -> Vec<bool> {
        (0..SIZE * SIZE).map(|i| i % SIZE < SIZE / 2).collect()
    }

    /// A short word: a few thin strokes, as a label is at half size.
    fn word(left: u32, top: u32) -> impl Fn(u32, u32) -> Option<[u8; 4]> {
        move |x, y| ((left..left + 12).contains(&x) && (top..top + 5).contains(&y) && x % 3 == 0).then_some(INK)
    }

    #[test]
    fn a_word_missing_on_a_surface_fails_and_the_same_change_in_the_scene_passes() {
        let plain = picture(|_, _| None);
        let on_surface = picture(word(8, 8));
        let in_scene = picture(word(SIZE / 2 + 20, 8));
        let strict = left_half();
        assert!(compare_pictures(&plain, &plain, &strict).is_ok());
        let missing = compare_pictures(&plain, &on_surface, &strict).expect_err("the word is gone");
        assert!(missing.summary.contains("blocks of the interface differ"), "{}", missing.summary);
        assert!(compare_pictures(&plain, &in_scene, &strict).is_ok(), "twenty pixels of a scene may differ");
    }

    #[test]
    fn text_in_another_colour_on_a_surface_fails() {
        let black = |x, y| word(8, 8)(x, y).map(|_| [0, 0, 0, 0xFF]);
        let pale = |x, y| word(8, 8)(x, y).map(|_| [0x9E, 0xAA, 0xAB, 0xFF]);
        let reference = picture(word(8, 8));
        assert!(compare_pictures(&picture(pale), &reference, &left_half()).is_err());
        // Ink is nearly black; the strict comparison still tells them apart.
        // The text list names the colour exactly; see `a_changed_line_is_named`.
        assert!(compare_pictures(&picture(black), &reference, &left_half()).is_err());
    }

    #[test]
    fn rounding_noise_passes_everywhere() {
        let noisy = picture(|x, y| Some(PAPER.map(|channel| channel - ((x + y) % 3) as u8)));
        assert!(compare_pictures(&noisy, &picture(|_, _| None), &left_half()).is_ok());
    }

    #[test]
    fn a_scene_that_changed_as_a_whole_fails() {
        let darker = picture(|x, _| (x >= SIZE / 2).then_some(PAPER.map(|channel| channel - 12)));
        let difference = compare_pictures(&darker, &picture(|_, _| None), &left_half()).expect_err("darker");
        assert!(difference.summary.contains("the scene differs"), "{}", difference.summary);
    }

    #[test]
    fn another_size_fails() {
        let small = RgbaImage::new(2, 2, PAPER.repeat(4)).expect("four pixels");
        assert!(compare_pictures(&small, &picture(|_, _| None), &left_half()).is_err());
    }

    #[test]
    fn a_changed_line_is_named() {
        let reference = "window 10x10 pixels\ntext \"Fold\" at 1.0 2.0 size 13 colour #1f2a2eff\n";
        assert_eq!(compare_text(reference, reference), Ok(()));
        let black = reference.replace("#1f2a2eff", "#000000ff");
        let difference = compare_text(&black, reference).expect_err("the colour changed");
        assert_eq!(
            difference,
            "- text \"Fold\" at 1.0 2.0 size 13 colour #1f2a2eff\n+ text \"Fold\" at 1.0 2.0 size 13 colour #000000ff"
        );
        let gone = compare_text("window 10x10 pixels\n", reference).expect_err("the label is gone");
        assert!(gone.starts_with("- text \"Fold\""), "{gone}");
    }

    /// The text list of the real program holds what a picture comparison
    /// used to miss: the step labels, the panel titles and the hint line.
    #[test]
    fn the_text_list_holds_labels_titles_and_the_hint() {
        let app = Headless::new(1280.0, 800.0);
        let list = describe(&app);
        for expected in [
            "text \"1  Fold\"",
            "text \"2  Shape\"",
            "text \"3  Throw\"",
            "text \"Paperplane\"",
            "text \"Steps\"",
            "control step-throw at",
            "control view at",
        ] {
            assert!(list.contains(expected), "{expected} is missing in:\n{list}");
        }
        let hint = app.texts().iter().find(|shown| shown.pos.y > 700.0 && shown.size == 13.0);
        assert!(hint.is_some(), "the hint line is listed:\n{list}");
    }
}
