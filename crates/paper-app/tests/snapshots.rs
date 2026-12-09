//! Reference pictures of the whole program, rendered by the headless runner
//! with the real renderer: each step on a desktop and a phone, the open
//! pull-up sheet, and the closed Throw step of a plane that does not fold.
//!
//! References live in `tests/snapshots/`, shrunk by [`SHRINK`] to keep the
//! repository small. The comparison tolerates the small differences between
//! GPUs and drivers; it fails on moved, missing or recoloured parts.
//!
//! Rewrite every reference after an intended change of the picture:
//!
//! ```text
//! PAPERPLANE_UPDATE_SNAPSHOTS=1 cargo test -p paper-app --test snapshots
//! ```
//!
//! Without a graphics adapter each test prints a SKIPPED line and passes.
//! A failed comparison writes the picture and a difference image to
//! `target/snapshot-failures/`.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use paper_app::headless::{Headless, SnapshotError};
use paper_render::RgbaImage;

mod common;

/// References are stored at a quarter of the pixels: half the width and half
/// the height.
const SHRINK: u32 = 2;
/// The mean difference per colour channel, 0 to 255, that still passes.
const MEAN_TOLERANCE: f64 = 2.0;
/// A pixel counts as changed if a channel differs by more than this.
const PIXEL_TOLERANCE: u8 = 48;
/// The share of changed pixels that still passes.
const CHANGED_TOLERANCE: f64 = 0.005;

const UPDATE: &str = "PAPERPLANE_UPDATE_SNAPSHOTS";

fn desktop() -> Headless {
    Headless::new(1280.0, 800.0)
}

fn phone() -> Headless {
    Headless::new(390.0, 844.0).scale(2.0).touch(true)
}

#[test]
fn fold_on_a_desktop() {
    check("fold-desktop", desktop());
}

#[test]
fn shape_on_a_desktop() {
    let mut app = desktop();
    app.click("step-shape").expect("the step control shows");
    check("shape-desktop", app);
}

#[test]
fn throw_on_a_desktop() {
    let mut app = desktop();
    app.click("step-throw").expect("the dart can be thrown");
    check("throw-desktop", app);
}

#[test]
fn fold_on_a_phone() {
    check("fold-phone", phone());
}

#[test]
fn shape_on_a_phone_with_the_sheet_open() {
    let mut app = phone();
    app.tap("step-shape").expect("the step control shows");
    app.tap("sheet-grip").expect("the grip shows");
    app.advance(0.5);
    check("shape-phone-sheet", app);
}

#[test]
fn throw_on_a_phone() {
    let mut app = phone();
    app.tap("step-throw").expect("the dart can be thrown");
    check("throw-phone", app);
}

/// The Throw step is closed and the hint line says why.
#[test]
fn a_plane_that_does_not_fold() {
    let mut app = Headless::with_core(common::broken_dart(), 1280.0, 800.0);
    app.click("step-shape").expect("shape stays open");
    check("broken-desktop", app);
}

fn check(name: &str, mut app: Headless) {
    let picture = match app.snapshot() {
        Ok(picture) => picture,
        Err(SnapshotError::NoGpu(error)) => {
            println!("SKIPPED snapshot {name}: no graphics adapter ({error})");
            return;
        }
        Err(error) => panic!("snapshot {name}: {error}"),
    };
    println!("snapshot {name} rendered on {}", app.adapter().unwrap_or_default());
    let picture = shrink(&picture, SHRINK);
    let reference_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots").join(format!("{name}.png"));
    if std::env::var_os(UPDATE).is_some() {
        picture.save_png(&reference_path).expect("the snapshot folder is writable");
        println!("updated {}", reference_path.display());
        return;
    }
    let reference = load(&reference_path)
        .unwrap_or_else(|| panic!("no reference {}; run with {UPDATE}=1 to create it", reference_path.display()));
    if let Err(difference) = compare(&picture, &reference) {
        let folder = failure_folder();
        picture.save_png(&folder.join(format!("{name}.png"))).expect("the target folder is writable");
        if let Some(diff) = difference.image {
            diff.save_png(&folder.join(format!("{name}-diff.png"))).expect("the target folder is writable");
        }
        panic!(
            "snapshot {name} differs from its reference: {}. Pictures in {}; if the change is intended, run with \
             {UPDATE}=1",
            difference.summary,
            folder.display()
        );
    }
}

struct Difference {
    summary: String,
    image: Option<RgbaImage>,
}

fn compare(picture: &RgbaImage, reference: &RgbaImage) -> Result<(), Difference> {
    if (picture.width(), picture.height()) != (reference.width(), reference.height()) {
        let summary = format!(
            "size {}x{} instead of {}x{}",
            picture.width(),
            picture.height(),
            reference.width(),
            reference.height()
        );
        return Err(Difference { summary, image: None });
    }
    let mut total = 0u64;
    let mut changed = 0usize;
    let mut diff = Vec::with_capacity(picture.pixels().len());
    for (a, b) in picture.pixels().chunks_exact(4).zip(reference.pixels().chunks_exact(4)) {
        let channel = |i: usize| a[i].abs_diff(b[i]);
        let largest = (0..3).map(channel).max().unwrap_or(0);
        total += (0..3).map(|i| u64::from(channel(i))).sum::<u64>();
        if largest > PIXEL_TOLERANCE {
            changed += 1;
        }
        // Changed pixels red on a dimmed copy of the reference.
        if largest > PIXEL_TOLERANCE {
            diff.extend_from_slice(&[255, 0, 0, 255]);
        } else {
            diff.extend(b[..3].iter().map(|v| v / 3).chain([255]));
        }
    }
    let pixels = picture.pixels().len() / 4;
    let mean = total as f64 / (pixels * 3) as f64;
    let share = changed as f64 / pixels as f64;
    if mean <= MEAN_TOLERANCE && share <= CHANGED_TOLERANCE {
        return Ok(());
    }
    Err(Difference {
        summary: format!(
            "mean difference {mean:.2} (at most {MEAN_TOLERANCE}), {:.2} % of pixels changed (at most {:.2} %)",
            share * 100.0,
            CHANGED_TOLERANCE * 100.0
        ),
        image: RgbaImage::new(picture.width(), picture.height(), diff),
    })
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

fn load(path: &Path) -> Option<RgbaImage> {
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
