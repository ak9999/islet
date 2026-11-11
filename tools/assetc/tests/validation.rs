//! The asset pipeline must reject art the GBA can't display, with a clear
//! message, and must be deterministic. Images are built in memory so each
//! test shows exactly what is wrong with its "broken" picture.

use assetc::generate::{ImageSource, generate};
use assetc::image::Image;
use assetc::manifest::Manifest;
use std::collections::BTreeMap;

/// Images by path, standing in for the `assets/` folder.
struct Mem(BTreeMap<String, Image>);

impl ImageSource for Mem {
    fn load(&self, rel: &str) -> Result<Image, String> {
        self.0.get(rel).cloned().ok_or_else(|| format!("{rel}: not found"))
    }
}

/// A 16×16 tile filled with one colour.
fn solid(c: [u8; 3]) -> Image {
    let mut img = Image::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            img.set(x, y, [c[0], c[1], c[2], 255]);
        }
    }
    img
}

/// A distinct, GBA-representable colour for index `i`.
fn colour(i: u32) -> [u8; 3] {
    [((i * 37) % 32 * 8) as u8, ((i * 11) % 32 * 8) as u8, ((i / 32) * 8 + 8) as u8]
}

const ONE_TILE: &str = r#"
[[tileset]]
name = "t"
image = "t.png"
tiles = [{ name = "A" }]
"#;

fn run(manifest: &str, images: &[(&str, Image)]) -> Result<Vec<String>, Vec<String>> {
    let m: Manifest = toml::from_str(manifest).expect("test manifest parses");
    let src = Mem(images.iter().map(|(k, v)| (k.to_string(), v.clone())).collect());
    generate(&m, &src).map(|o| o.files.keys().cloned().collect())
}

fn expect_error(manifest: &str, images: &[(&str, Image)], needle: &str) {
    match run(manifest, images) {
        Ok(_) => panic!("expected an error containing `{needle}`, but the build succeeded"),
        Err(errs) => assert!(
            errs.iter().any(|e| e.contains(needle)),
            "expected an error containing `{needle}`, got: {errs:#?}"
        ),
    }
}

#[test]
fn good_tile_passes() {
    let files = run(ONE_TILE, &[("t.png", solid([8, 16, 24]))]).unwrap();
    assert!(files.iter().any(|f| f.ends_with("tiles.rs")));
    assert!(files.iter().any(|f| f.ends_with("atlas.png")));
}

/// The deliberately broken test image from the M2 acceptance criteria: one
/// 8×8 block uses 16 colours, but a GBA tile can only use 15.
#[test]
fn too_many_colours_in_one_8x8_block_is_rejected() {
    let mut img = solid([0, 0, 0]);
    for i in 0..16 {
        img.set(i % 8, i / 8, {
            let c = colour(i + 1);
            [c[0], c[1], c[2], 255]
        });
    }
    // 16 new colours + the black background = 17 in the top-left block.
    expect_error(ONE_TILE, &[("t.png", img)], "has 17 colours; the GBA allows 15");
}

#[test]
fn semi_transparent_pixel_is_rejected() {
    let mut img = solid([8, 8, 8]);
    img.set(3, 5, [255, 0, 0, 128]);
    expect_error(ONE_TILE, &[("t.png", img)], "pixel (3,5) is semi-transparent");
}

#[test]
fn tileset_size_must_be_multiple_of_16() {
    expect_error(ONE_TILE, &[("t.png", Image::new(20, 16))], "not a multiple of 16");
}

#[test]
fn too_many_background_palettes_is_rejected() {
    // 17 tiles × 4 blocks, each block with its own 15 colours that no other
    // block shares: needs far more than 16 palettes.
    let mut img = Image::new(16 * 17, 16);
    for t in 0..17u32 {
        for b in 0..4u32 {
            let (bx, by) = (t * 16 + (b % 2) * 8, (b / 2) * 8);
            for p in 0..64u32 {
                let c = colour((t * 4 + b) * 15 + p % 15);
                img.set(bx + p % 8, by + p / 8, [c[0], c[1], c[2], 255]);
            }
        }
    }
    let names: Vec<String> = (0..17).map(|i| format!("{{ name = \"T{i}\" }}")).collect();
    let manifest =
        format!("[[tileset]]\nname = \"t\"\nimage = \"t.png\"\ntiles = [{}]\n", names.join(", "));
    expect_error(&manifest, &[("t.png", img)], "but the GBA has only 16");
}

#[test]
fn sprite_rules() {
    let sheet = solid([8, 8, 8]);
    let bad_shape = r#"
[[sprite]]
name = "S"
image = "s.png"
frame = [16, 24]
"#;
    expect_error(bad_shape, &[("s.png", sheet.clone())], "not a GBA sprite shape");

    let bad_frame = r#"
[[sprite]]
name = "S"
image = "s.png"
frame = [16, 16]
anim = [{ name = "RUN", frames = [0, 1], ticks = 4 }]
"#;
    expect_error(bad_frame, &[("s.png", sheet.clone())], "uses frame 1, but the sheet has 1");

    let mut colourful = Image::new(16, 16);
    for i in 0..16 {
        let c = colour(i + 1);
        colourful.set(i, 0, [c[0], c[1], c[2], 255]);
    }
    let ok = "[[sprite]]\nname = \"S\"\nimage = \"s.png\"\nframe = [16, 16]\n";
    expect_error(ok, &[("s.png", colourful)], "uses 16 colours");
}

#[test]
fn names_must_be_constants_and_unique() {
    let m = r#"
[[tileset]]
name = "t"
image = "t.png"
tiles = [{ name = "grass" }, { name = "A" }, { name = "A" }]
"#;
    let img = Image::new(48, 16);
    expect_error(m, &[("t.png", img.clone())], "`grass` must be UPPER_SNAKE_CASE");
    expect_error(m, &[("t.png", img)], "`A` is used twice");
}

#[test]
fn output_is_deterministic() {
    let m: Manifest = toml::from_str(ONE_TILE).unwrap();
    let src = Mem([("t.png".to_string(), solid([24, 8, 0]))].into());
    let a = generate(&m, &src).unwrap().files;
    let b = generate(&m, &src).unwrap().files;
    assert_eq!(a, b);
}
