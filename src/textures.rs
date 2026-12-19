//! Procedural PBR fabric pattern synthesizer and custom PNG/JPG/BMP/TGA texture loader
//! (`mods/ties/` & `mods/viper-neckties/ties/`) for `viper-neckties`.
//!
//! Pure `#![no_std]` + `alloc` — fully host unit-testable.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::config::{FabricFinish, PatternKind, TiePreset};

/// Procedural texture resolution (width = height = 128 -> 64 KiB RGBA, fast & crisp).
pub const TEX_SIZE: u32 = 128;

/// Maximum custom texture file size read from `mods/ties/` (4 MiB).
const MAX_CUSTOM_TEX_BYTES: usize = 4 * 1024 * 1024;

/// Decoded RGBA8 image buffer with bilinear UV sampling.
#[derive(Clone, Debug)]
pub struct TieTexture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl TieTexture {
    /// Generates a procedural fabric texture matching `preset` (or loads its custom file when
    /// `PatternKind::CustomTexture` is active and found on disk; falls back to `SolidSilk` if
    /// the custom file is missing or unreadable).
    pub fn for_preset(preset: &TiePreset) -> Self {
        if preset.pattern == PatternKind::CustomTexture && !preset.custom_texture.is_empty() {
            if let Some(tex) = load_custom_texture(&preset.custom_texture) {
                return tex;
            }
        }
        generate_procedural(
            preset.pattern,
            preset.finish,
            preset.primary_rgb,
            preset.accent_rgb,
        )
    }

    /// Bilinearly samples the texture at normalized coordinates `(u, v)` with repeat wrapping,
    /// returning linear-friendly `[r, g, b, a]` in `0.0..=1.0`.
    pub fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        if self.width == 0 || self.height == 0 || self.rgba.len() < 4 {
            return [1.0, 1.0, 1.0, 1.0];
        }
        let u = u - floor_f32(u);
        let v = v - floor_f32(v);
        let fx = u * self.width as f32;
        let fy = v * self.height as f32;
        let x0 = (floor_f32(fx) as u32) % self.width;
        let y0 = (floor_f32(fy) as u32) % self.height;
        let x1 = (x0 + 1) % self.width;
        let y1 = (y0 + 1) % self.height;
        let tx = fx - floor_f32(fx);
        let ty = fy - floor_f32(fy);

        let c00 = self.pixel(x0, y0);
        let c10 = self.pixel(x1, y0);
        let c01 = self.pixel(x0, y1);
        let c11 = self.pixel(x1, y1);

        let mut out = [0.0f32; 4];
        for k in 0..4 {
            let top = c00[k] + (c10[k] - c00[k]) * tx;
            let bot = c01[k] + (c11[k] - c01[k]) * tx;
            out[k] = (top + (bot - top) * ty) / 255.0;
        }
        out
    }

    #[inline]
    fn pixel(&self, x: u32, y: u32) -> [f32; 4] {
        let idx = ((y * self.width + x) as usize) * 4;
        if idx + 3 < self.rgba.len() {
            [
                self.rgba[idx] as f32,
                self.rgba[idx + 1] as f32,
                self.rgba[idx + 2] as f32,
                self.rgba[idx + 3] as f32,
            ]
        } else {
            [255.0, 255.0, 255.0, 255.0]
        }
    }
}

/// Synthesizes a seamless `TEX_SIZE x TEX_SIZE` RGBA8 texture for any of the 9 procedural
/// patterns modulated by the selected [`FabricFinish`].
pub fn generate_procedural(
    pattern: PatternKind,
    finish: FabricFinish,
    primary: [u8; 3],
    accent: [u8; 3],
) -> TieTexture {
    let w = TEX_SIZE;
    let h = TEX_SIZE;
    let mut rgba = vec![0u8; (w * h * 4) as usize];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let base = eval_pattern(pattern, u, v, x, y, primary, accent);
            let weave = eval_finish_weave(finish, x, y);
            let r = clamp_u8(base[0] * weave);
            let g = clamp_u8(base[1] * weave);
            let b = clamp_u8(base[2] * weave);
            let idx = ((y * w + x) as usize) * 4;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = 255;
        }
    }

    TieTexture { width: w, height: h, rgba }
}

fn eval_pattern(
    pattern: PatternKind,
    u: f32,
    v: f32,
    x: u32,
    y: u32,
    primary: [u8; 3],
    accent: [u8; 3],
) -> [f32; 3] {
    let p = [primary[0] as f32, primary[1] as f32, primary[2] as f32];
    let a = [accent[0] as f32, accent[1] as f32, accent[2] as f32];

    match pattern {
        PatternKind::SolidSilk | PatternKind::CustomTexture => p,

        PatternKind::RegimentalStripes => {
            // Classic British regimental diagonal stripe band + thin twin accent border.
            let diag = (u * 3.0 + v * 3.0) - floor_f32(u * 3.0 + v * 3.0);
            if (0.12..0.28).contains(&diag) {
                a
            } else if (0.31..0.35).contains(&diag) || (0.06..0.09).contains(&diag) {
                lerp3(p, a, 0.72)
            } else {
                p
            }
        }

        PatternKind::FinePinstripes => {
            let stripe = (u * 12.0 + v * 2.0) - floor_f32(u * 12.0 + v * 2.0);
            if stripe < 0.14 {
                lerp3(p, a, 0.85)
            } else {
                p
            }
        }

        PatternKind::PolkaDots => {
            // Staggered hexagonal polka dot lattice.
            let gx = u * 8.0;
            let gy = v * 8.0;
            let row = floor_f32(gy) as i32;
            let sx = gx + if row & 1 != 0 { 0.5 } else { 0.0 };
            let cx = sx - floor_f32(sx) - 0.5;
            let cy = gy - floor_f32(gy) - 0.5;
            let d2 = cx * cx + cy * cy;
            if d2 < 0.045 {
                a
            } else if d2 < 0.062 {
                lerp3(p, a, 0.45)
            } else {
                p
            }
        }

        PatternKind::TartanPlaid => {
            let px = (u * 4.0) - floor_f32(u * 4.0);
            let py = (v * 4.0) - floor_f32(v * 4.0);
            let band_x = px < 0.22 || (0.45..0.55).contains(&px);
            let band_y = py < 0.22 || (0.45..0.55).contains(&py);
            let thin_x = (0.74..0.78).contains(&px);
            let thin_y = (0.74..0.78).contains(&py);
            let dark = [p[0] * 0.42, p[1] * 0.42, p[2] * 0.42];
            if thin_x || thin_y {
                a
            } else if band_x && band_y {
                lerp3(dark, a, 0.40)
            } else if band_x || band_y {
                lerp3(p, dark, 0.55)
            } else {
                p
            }
        }

        PatternKind::CheckeredGingham => {
            let cx = ((u * 10.0) as u32) & 1;
            let cy = ((v * 10.0) as u32) & 1;
            match (cx, cy) {
                (0, 0) => p,
                (1, 1) => a,
                _ => lerp3(p, a, 0.50),
            }
        }

        PatternKind::ViceSunset => {
            // Iconic Leonida / Vice City neon gradient (top-to-bottom along V) with retro scanlines.
            let c_top = [255.0, 42.0, 148.0]; // Vice neon pink
            let c_mid = [255.0, 132.0, 62.0]; // Sunset coral-orange
            let c_bot = [48.0, 224.0, 245.0]; // Ocean cyan
            let grad = if v < 0.55 {
                lerp3(c_top, c_mid, v / 0.55)
            } else {
                lerp3(c_mid, c_bot, (v - 0.55) / 0.45)
            };
            // Blend subtly with user's primary tint so swatches still personalize it.
            let tinted = lerp3(grad, p, 0.18);
            let stripe = ((v * 24.0) - floor_f32(v * 24.0)) < 0.12 && v > 0.35 && v < 0.70;
            if stripe { lerp3(tinted, [255.0, 232.0, 128.0], 0.55) } else { tinted }
        }

        PatternKind::Herringbone => {
            let col = (x / 8) & 1;
            let diag = if col == 0 { (x + y) % 8 } else { (x.wrapping_sub(y)) % 8 };
            if diag < 4 {
                lerp3(p, a, 0.34)
            } else {
                [p[0] * 0.84, p[1] * 0.84, p[2] * 0.84]
            }
        }

        PatternKind::Paisley => {
            // Repeating ornate teardrop / medallion motif.
            let gx = u * 5.0;
            let gy = v * 5.0;
            let row = floor_f32(gy) as i32;
            let sx = gx + if row & 1 != 0 { 0.5 } else { 0.0 };
            let cx = sx - floor_f32(sx) - 0.5;
            let cy = gy - floor_f32(gy) - 0.5;
            // Curved teardrop distance approximation.
            let bend = cx - 0.16 * cy * cy;
            let rx = bend / 0.24;
            let ry = cy / 0.36;
            let r2 = rx * rx + ry * ry;
            if r2 < 0.18 {
                a
            } else if r2 < 0.42 {
                lerp3(p, a, 0.60)
            } else if r2 < 0.58 {
                [p[0] * 0.65, p[1] * 0.65, p[2] * 0.65]
            } else {
                p
            }
        }
    }
}

#[inline]
fn eval_finish_weave(finish: FabricFinish, x: u32, y: u32) -> f32 {
    match finish {
        FabricFinish::SilkSheen => {
            // Fine diagonal silk twill.
            let t = ((x + y) & 3) as f32;
            0.96 + 0.025 * t
        }
        FabricFinish::MatteWool => {
            // Subtle organic wool grain.
            let h = ((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) >> 24) & 0xFF;
            0.88 + (h as f32 / 255.0) * 0.16
        }
        FabricFinish::SatinGloss => {
            // Ultra-smooth satin sheen.
            let t = ((x + y * 2) & 7) as f32;
            0.99 + 0.012 * (if t < 4.0 { t } else { 7.0 - t })
        }
        FabricFinish::TexturedKnit => {
            // Chunky horizontal knit ribs.
            let rib = if (y & 3) < 2 { 1.06 } else { 0.86 };
            let stitch = if ((x + (y / 2)) & 1) == 0 { 1.03 } else { 0.94 };
            rib * stitch
        }
    }
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn clamp_u8(v: f32) -> u8 {
    v.clamp(0.0, 255.0) as u8
}

#[inline]
fn floor_f32(v: f32) -> f32 {
    let i = v as i32 as f32;
    if v < i { i - 1.0 } else { i }
}

// -------------------------------------------------------------------------------------------------
// Custom Texture Folder Discovery & Image Decoders (PNG / JPEG / BMP / TGA)
// -------------------------------------------------------------------------------------------------

/// Lists supported custom tie texture files inside `<game>/mods/ties/` and
/// `<game>/mods/viper-neckties/ties/`.
pub fn discover_custom_textures() -> Vec<String> {
    let mut found = Vec::new();
    let root = viper::files::game_folder();
    if root.is_empty() {
        return found;
    }
    let dirs = [
        format!("{root}\\mods\\ties"),
        format!("{root}\\mods\\viper-neckties\\ties"),
    ];
    for dir in dirs {
        let wide = viper_rt::sys::WidePath::join(&[], &dir);
        if let Some(entries) = viper_rt::sys::list_dir(&wide) {
            for e in entries {
                if !e.is_dir && is_supported_image_ext(&e.name) && !found.iter().any(|x| x == &e.name) {
                    found.push(e.name);
                }
            }
        }
    }
    found.sort();
    found
}

/// Loads and decodes `filename` from `<game>/mods/ties/` or `<game>/mods/viper-neckties/ties/`.
pub fn load_custom_texture(filename: &str) -> Option<TieTexture> {
    if filename.is_empty()
        || filename.contains("..")
        || filename.contains('/')
        || filename.contains('\\')
    {
        return None;
    }
    let root = viper::files::game_folder();
    if root.is_empty() {
        return None;
    }
    let paths = [
        format!("{root}\\mods\\ties\\{filename}"),
        format!("{root}\\mods\\viper-neckties\\ties\\{filename}"),
    ];
    for path in paths {
        let wide = viper_rt::sys::WidePath::join(&[], &path);
        if let Some(bytes) = viper_rt::sys::read_file(&wide, MAX_CUSTOM_TEX_BYTES) {
            if let Some(tex) = decode_image(&bytes, filename) {
                return Some(tex);
            }
        }
    }
    None
}

pub fn is_supported_image_ext(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".bmp")
        || lower.ends_with(".tga")
}

/// Decodes PNG, JPEG, BMP, or TGA bytes into an RGBA8 [`TieTexture`].
pub fn decode_image(bytes: &[u8], filename_hint: &str) -> Option<TieTexture> {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return decode_png(bytes);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        return decode_jpeg(bytes);
    }
    if bytes.len() >= 2 && &bytes[0..2] == b"BM" {
        return decode_bmp(bytes);
    }
    if filename_hint.to_ascii_lowercase().ends_with(".tga") {
        return decode_tga(bytes);
    }
    None
}

fn decode_jpeg(bytes: &[u8]) -> Option<TieTexture> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;

    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut dec = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
    let rgba = dec.decode().ok()?;
    let info = dec.info()?;
    let w = info.width as u32;
    let h = info.height as u32;
    if w == 0 || h == 0 || w > 2048 || h > 2048 || rgba.len() < (w * h * 4) as usize {
        return None;
    }
    Some(TieTexture { width: w, height: h, rgba })
}

/// Pure `#![no_std]` PNG decoder supporting 8-bit Grayscale, RGB, Indexed (PLTE), Grayscale+Alpha,
/// and RGBA images with all 5 PNG scanline filters.
pub fn decode_png(bytes: &[u8]) -> Option<TieTexture> {
    if bytes.len() < 33 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut idat = Vec::new();

    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.checked_add(len)?;
        if data_end + 4 > bytes.len() {
            break;
        }
        let chunk = &bytes[data_start..data_end];
        match kind {
            b"IHDR" if chunk.len() >= 13 => {
                width = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                height = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                bit_depth = chunk[8];
                color_type = chunk[9];
                if chunk[12] != 0 {
                    return None; // Interlaced PNGs not supported
                }
            }
            b"PLTE" => {
                for rgb in chunk.chunks_exact(3) {
                    palette.push([rgb[0], rgb[1], rgb[2]]);
                }
            }
            b"IDAT" => idat.extend_from_slice(chunk),
            b"IEND" => break,
            _ => {}
        }
        pos = data_end + 4;
    }

    if width == 0 || height == 0 || width > 2048 || height > 2048 || bit_depth != 8 {
        return None;
    }
    let bpp: usize = match color_type {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return None,
    };

    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).ok()?;
    let stride = (width as usize) * bpp;
    let expected = (height as usize) * (stride + 1);
    if raw.len() < expected {
        return None;
    }

    let mut recon = vec![0u8; (height as usize) * stride];
    for y in 0..height as usize {
        let filt = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..y * (stride + 1) + 1 + stride];
        let row_off = y * stride;
        for i in 0..stride {
            let a = if i >= bpp { recon[row_off + i - bpp] } else { 0 };
            let b = if y > 0 { recon[row_off - stride + i] } else { 0 };
            let c = if y > 0 && i >= bpp { recon[row_off - stride + i - bpp] } else { 0 };
            let val = match filt {
                0 => src[i],
                1 => src[i].wrapping_add(a),
                2 => src[i].wrapping_add(b),
                3 => src[i].wrapping_add(((a as u16 + b as u16) >> 1) as u8),
                4 => src[i].wrapping_add(paeth(a, b, c)),
                _ => return None,
            };
            recon[row_off + i] = val;
        }
    }

    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height as usize {
        let row = &recon[y * stride..(y + 1) * stride];
        for x in 0..width as usize {
            match color_type {
                0 => {
                    let g = row[x];
                    rgba.extend_from_slice(&[g, g, g, 255]);
                }
                2 => {
                    let o = x * 3;
                    rgba.extend_from_slice(&[row[o], row[o + 1], row[o + 2], 255]);
                }
                3 => {
                    let c = palette.get(row[x] as usize).copied().unwrap_or([255, 255, 255]);
                    rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
                }
                4 => {
                    let o = x * 2;
                    rgba.extend_from_slice(&[row[o], row[o], row[o], row[o + 1]]);
                }
                6 => {
                    let o = x * 4;
                    rgba.extend_from_slice(&[row[o], row[o + 1], row[o + 2], row[o + 3]]);
                }
                _ => return None,
            }
        }
    }
    Some(TieTexture { width, height, rgba })
}

#[inline]
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (a as i32, b as i32, c as i32);
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Pure `#![no_std]` uncompressed 24/32-bit BMP decoder.
pub fn decode_bmp(bytes: &[u8]) -> Option<TieTexture> {
    if bytes.len() < 54 || &bytes[0..2] != b"BM" {
        return None;
    }
    let data_off = u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]) as usize;
    let w = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let h_raw = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
    let bpp = u16::from_le_bytes([bytes[28], bytes[29]]);
    let comp = u32::from_le_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]);
    if w <= 0 || h_raw == 0 || w > 2048 || h_raw.abs() > 2048 || (bpp != 24 && bpp != 32) || comp != 0 {
        return None;
    }
    let width = w as u32;
    let height = h_raw.unsigned_abs();
    let top_down = h_raw < 0;
    let bytes_per_px = (bpp / 8) as usize;
    let row_stride = ((width as usize * bytes_per_px) + 3) & !3;
    if data_off + row_stride * (height as usize) > bytes.len() {
        return None;
    }

    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for y in 0..height as usize {
        let src_y = if top_down { y } else { height as usize - 1 - y };
        let row = &bytes[data_off + src_y * row_stride..];
        for x in 0..width as usize {
            let so = x * bytes_per_px;
            let doff = (y * width as usize + x) * 4;
            rgba[doff] = row[so + 2];
            rgba[doff + 1] = row[so + 1];
            rgba[doff + 2] = row[so];
            rgba[doff + 3] = if bytes_per_px == 4 { row[so + 3] } else { 255 };
        }
    }
    Some(TieTexture { width, height, rgba })
}

/// Pure `#![no_std]` 24/32-bit uncompressed & RLE TGA decoder.
pub fn decode_tga(bytes: &[u8]) -> Option<TieTexture> {
    if bytes.len() < 18 {
        return None;
    }
    let id_len = bytes[0] as usize;
    let img_type = bytes[2];
    let width = u16::from_le_bytes([bytes[12], bytes[13]]) as u32;
    let height = u16::from_le_bytes([bytes[14], bytes[15]]) as u32;
    let bpp = bytes[16];
    let desc = bytes[17];
    if width == 0 || height == 0 || width > 2048 || height > 2048 || (bpp != 24 && bpp != 32) {
        return None;
    }
    if img_type != 2 && img_type != 10 {
        return None;
    }
    let bytes_per_px = (bpp / 8) as usize;
    let mut pos = 18 + id_len;
    let total = (width * height) as usize;
    let mut pixels = Vec::with_capacity(total * 4);

    if img_type == 2 {
        if pos + total * bytes_per_px > bytes.len() {
            return None;
        }
        for _ in 0..total {
            let b = bytes[pos];
            let g = bytes[pos + 1];
            let r = bytes[pos + 2];
            let a = if bytes_per_px == 4 { bytes[pos + 3] } else { 255 };
            pixels.extend_from_slice(&[r, g, b, a]);
            pos += bytes_per_px;
        }
    } else {
        while pixels.len() < total * 4 && pos < bytes.len() {
            let hdr = bytes[pos];
            pos += 1;
            let count = ((hdr & 0x7F) as usize) + 1;
            if hdr & 0x80 != 0 {
                if pos + bytes_per_px > bytes.len() {
                    return None;
                }
                let b = bytes[pos];
                let g = bytes[pos + 1];
                let r = bytes[pos + 2];
                let a = if bytes_per_px == 4 { bytes[pos + 3] } else { 255 };
                pos += bytes_per_px;
                for _ in 0..count {
                    if pixels.len() >= total * 4 {
                        break;
                    }
                    pixels.extend_from_slice(&[r, g, b, a]);
                }
            } else {
                if pos + count * bytes_per_px > bytes.len() {
                    return None;
                }
                for _ in 0..count {
                    if pixels.len() >= total * 4 {
                        break;
                    }
                    let b = bytes[pos];
                    let g = bytes[pos + 1];
                    let r = bytes[pos + 2];
                    let a = if bytes_per_px == 4 { bytes[pos + 3] } else { 255 };
                    pixels.extend_from_slice(&[r, g, b, a]);
                    pos += bytes_per_px;
                }
            }
        }
    }

    if pixels.len() != total * 4 {
        return None;
    }
    // Flip vertically if origin is bottom-left (bit 5 == 0).
    if desc & 0x20 == 0 {
        let row_bytes = (width as usize) * 4;
        let mut flipped = vec![0u8; total * 4];
        for y in 0..height as usize {
            let src_y = height as usize - 1 - y;
            flipped[y * row_bytes..(y + 1) * row_bytes]
                .copy_from_slice(&pixels[src_y * row_bytes..(src_y + 1) * row_bytes]);
        }
        pixels = flipped;
    }
    Some(TieTexture { width, height, rgba: pixels })
}

// -------------------------------------------------------------------------------------------------
// Unit Tests
// -------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_procedural_patterns_and_finishes_generate_valid_textures() {
        for pat in PatternKind::ALL {
            for fin in FabricFinish::ALL {
                let tex = generate_procedural(pat, fin, [168, 20, 34], [242, 201, 76]);
                assert_eq!(tex.width, TEX_SIZE);
                assert_eq!(tex.height, TEX_SIZE);
                assert_eq!(tex.rgba.len(), (TEX_SIZE * TEX_SIZE * 4) as usize);
                let s = tex.sample(0.25, 0.75);
                assert!(s.iter().all(|c| c.is_finite() && *c >= 0.0 && *c <= 1.0));
                assert_eq!(s[3], 1.0);
            }
        }
    }

    #[test]
    fn bmp_24bit_decode_roundtrip() {
        // Minimal 2x1 24-bit BMP (red, blue)
        let mut bmp = vec![0u8; 54 + 8];
        bmp[0..2].copy_from_slice(b"BM");
        bmp[10..14].copy_from_slice(&54u32.to_le_bytes());
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&2i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&1i32.to_le_bytes());
        bmp[26..28].copy_from_slice(&1u16.to_le_bytes());
        bmp[28..30].copy_from_slice(&24u16.to_le_bytes());
        // BGR pixels: (0,0,255)=red, (255,0,0)=blue
        bmp[54..60].copy_from_slice(&[0, 0, 255, 255, 0, 0]);

        let tex = decode_bmp(&bmp).expect("valid bmp");
        assert_eq!((tex.width, tex.height), (2, 1));
        assert_eq!(&tex.rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&tex.rgba[4..8], &[0, 0, 255, 255]);
    }

    #[test]
    fn tga_24bit_decode_roundtrip() {
        let mut tga = vec![0u8; 18 + 6];
        tga[2] = 2; // uncompressed true-color
        tga[12..14].copy_from_slice(&2u16.to_le_bytes());
        tga[14..16].copy_from_slice(&1u16.to_le_bytes());
        tga[16] = 24;
        tga[17] = 0x20; // top-left origin
        tga[18..24].copy_from_slice(&[10, 200, 30, 250, 40, 50]);

        let tex = decode_tga(&tga).expect("valid tga");
        assert_eq!((tex.width, tex.height), (2, 1));
        assert_eq!(&tex.rgba[0..4], &[30, 200, 10, 255]);
        assert_eq!(&tex.rgba[4..8], &[50, 40, 250, 255]);
    }
}
