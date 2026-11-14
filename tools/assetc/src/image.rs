//! Minimal RGBA image type plus PNG load/save and GBA colour helpers.

use std::io::Cursor;

/// An 8-bit RGBA image, row-major.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Image {
    /// Width in pixels.
    pub w: u32,
    /// Height in pixels.
    pub h: u32,
    /// `w * h` pixels.
    pub px: Vec<[u8; 4]>,
}

/// Fully transparent pixel.
pub const CLEAR: [u8; 4] = [0, 0, 0, 0];

impl Image {
    /// A fully transparent image.
    pub fn new(w: u32, h: u32) -> Image {
        Image { w, h, px: vec![CLEAR; (w * h) as usize] }
    }

    /// Decode PNG bytes (any colour type) into RGBA.
    pub fn decode_png(bytes: &[u8]) -> Result<Image, String> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        let size = reader.output_buffer_size().ok_or("image too large")?;
        let mut buf = vec![0; size];
        let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let data = &buf[..info.buffer_size()];
        let px: Vec<[u8; 4]> = match info.color_type {
            png::ColorType::Rgba => data.as_chunks::<4>().0.to_vec(),
            png::ColorType::Rgb => {
                data.as_chunks::<3>().0.iter().map(|&[r, g, b]| [r, g, b, 255]).collect()
            }
            png::ColorType::GrayscaleAlpha => {
                data.as_chunks::<2>().0.iter().map(|&[g, a]| [g, g, g, a]).collect()
            }
            png::ColorType::Grayscale => data.iter().map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::Indexed => return Err("indexed PNG was not expanded".into()),
        };
        Ok(Image { w: info.width, h: info.height, px })
    }

    /// Load a PNG file.
    pub fn load(path: &std::path::Path) -> Result<Image, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Image::decode_png(&bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Encode as an RGBA PNG. Same pixels always give the same bytes.
    pub fn encode_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.w, self.h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_compression(png::Compression::High);
            let flat: Vec<u8> = self.px.iter().flatten().copied().collect();
            // Writing to a Vec can't fail for a well-formed image.
            if let Ok(mut w) = enc.write_header() {
                let _ = w.write_image_data(&flat);
            }
        }
        out
    }

    /// Pixel at (x, y); transparent outside the image.
    pub fn get(&self, x: u32, y: u32) -> [u8; 4] {
        if x < self.w && y < self.h { self.px[(y * self.w + x) as usize] } else { CLEAR }
    }

    /// Set pixel (x, y); ignored outside the image.
    pub fn set(&mut self, x: u32, y: u32, c: [u8; 4]) {
        if x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    /// Copy a rectangle out. Errors if it extends past the image.
    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Result<Image, String> {
        if x + w > self.w || y + h > self.h {
            return Err(format!(
                "rectangle {w}×{h} at ({x},{y}) is outside the {}×{} image",
                self.w, self.h
            ));
        }
        let mut out = Image::new(w, h);
        for yy in 0..h {
            for xx in 0..w {
                out.set(xx, yy, self.get(x + xx, y + yy));
            }
        }
        Ok(out)
    }

    /// Draw `src` on top at (dx, dy). Pixels with alpha ≥ 128 replace what is
    /// below; the rest are skipped (the GBA has no partial transparency).
    pub fn draw_over(&mut self, src: &Image, dx: u32, dy: u32) {
        for y in 0..src.h {
            for x in 0..src.w {
                let c = src.get(x, y);
                if c[3] >= 128 {
                    self.set(dx + x, dy + y, [c[0], c[1], c[2], 255]);
                }
            }
        }
    }

    /// Every opaque pixel replaced by `rgb` (used to recolour the font).
    pub fn tinted(&self, rgb: [u8; 3]) -> Image {
        let px = self
            .px
            .iter()
            .map(|&c| if c[3] == 0 { c } else { [rgb[0], rgb[1], rgb[2], c[3]] })
            .collect();
        Image { w: self.w, h: self.h, px }
    }

    /// Rotated 90° clockwise.
    pub fn rotate90(&self) -> Image {
        let mut out = Image::new(self.h, self.w);
        for y in 0..self.h {
            for x in 0..self.w {
                out.set(self.h - 1 - y, x, self.get(x, y));
            }
        }
        out
    }

    /// Every pixel snapped to the GBA's 15-bit colours (and expanded back to
    /// 8 bits), so desktop shows exactly what the GBA can show.
    pub fn to_gba_colours(&self) -> Image {
        let px =
            self.px.iter().map(|&c| if c[3] == 0 { CLEAR } else { expand555(rgb555(c)) }).collect();
        Image { w: self.w, h: self.h, px }
    }
}

/// GBA 15-bit colour `0bbbbbgggggrrrrr` of an RGBA pixel (alpha ignored).
pub fn rgb555(c: [u8; 4]) -> u16 {
    let (r, g, b) = (u16::from(c[0] >> 3), u16::from(c[1] >> 3), u16::from(c[2] >> 3));
    r | (g << 5) | (b << 10)
}

/// Back from 15-bit to opaque 8-bit RGBA (`x << 3 | x >> 2` per channel).
pub fn expand555(v: u16) -> [u8; 4] {
    let ch = |s: u16| {
        let x = ((v >> s) & 0x1f) as u8;
        (x << 3) | (x >> 2)
    };
    [ch(0), ch(5), ch(10), 255]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip() {
        let mut img = Image::new(3, 2);
        img.set(0, 0, [255, 0, 0, 255]);
        img.set(2, 1, [1, 2, 3, 255]);
        let bytes = img.encode_png();
        assert_eq!(Image::decode_png(&bytes).unwrap(), img);
        assert_eq!(bytes, img.encode_png(), "encoding is deterministic");
    }

    #[test]
    fn colour_conversion() {
        assert_eq!(rgb555([255, 0, 0, 255]), 0x001f);
        assert_eq!(rgb555([0, 0, 255, 255]), 0x7c00);
        assert_eq!(expand555(0x7fff), [255, 255, 255, 255]);
        assert_eq!(expand555(rgb555([200, 100, 50, 255])), [206, 99, 49, 255]);
    }

    #[test]
    fn rotate() {
        let mut a = Image::new(2, 1);
        a.set(0, 0, [1, 1, 1, 255]);
        let r = a.rotate90();
        assert_eq!((r.w, r.h), (1, 2));
        assert_eq!(r.get(0, 0), [1, 1, 1, 255], "left pixel ends up on top");
    }

    #[test]
    fn crop_and_draw() {
        let mut a = Image::new(4, 4);
        a.set(1, 1, [9, 9, 9, 255]);
        let c = a.crop(1, 1, 2, 2).unwrap();
        assert_eq!(c.get(0, 0), [9, 9, 9, 255]);
        assert!(a.crop(3, 3, 2, 2).is_err());
        let mut b = Image::new(2, 2);
        b.draw_over(&c, 0, 0);
        assert_eq!(b.get(0, 0), [9, 9, 9, 255]);
        assert_eq!(b.get(1, 1), CLEAR);
    }
}
