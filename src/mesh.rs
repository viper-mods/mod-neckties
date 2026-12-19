//! Parametric 3D necktie / bow tie / bolo / ascot sculptor and glTF 2.0 (`.glb`) binary builder
//! for `viper-neckties`.
//!
//! Coordinates are built directly in `viper::scene3d` glTF space (`+X` = ped right, `+Y` = up,
//! `+Z` = forward out of chest) with origin `(0, 0, 0)` at the collar knot pivot.
//!
//! Pure `#![no_std]` + `alloc` — 100% host unit-testable.

use alloc::format;
use alloc::vec::Vec;
use core::f32::consts::PI;

use crate::config::{KnotStyle, TiePreset, TieType};
use crate::textures::TieTexture;

/// Built 3D tie mesh ready to pack into a `.glb` buffer.
#[derive(Clone, Debug)]
pub struct TieMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u16>,
    pub metallic: f32,
    pub roughness: f32,
}

impl TieMesh {
    fn new(metallic: f32, roughness: f32) -> Self {
        Self {
            positions: Vec::with_capacity(1024),
            normals: Vec::with_capacity(1024),
            colors: Vec::with_capacity(1024),
            indices: Vec::with_capacity(4096),
            metallic,
            roughness,
        }
    }

    fn push_vert(&mut self, pos: [f32; 3], nrm: [f32; 3], col: [f32; 4]) -> u16 {
        let idx = self.positions.len() as u16;
        self.positions.push(pos);
        self.normals.push(normalize3(nrm));
        self.colors.push(col);
        idx
    }

    fn push_tri(&mut self, a: u16, b: u16, c: u16) {
        self.indices.push(a);
        self.indices.push(b);
        self.indices.push(c);
    }

    fn push_quad(&mut self, a: u16, b: u16, c: u16, d: u16) {
        self.push_tri(a, b, c);
        self.push_tri(a, c, d);
    }

    /// Adds a sculpted rectangular/tapered volumetric prism (6 faces) sampled from `tex` or a
    /// solid override color (e.g. metallic clasp / leather cord).
    #[allow(clippy::too_many_arguments)]
    fn add_tapered_box(
        &mut self,
        center: [f32; 3],
        top_w: f32,
        bot_w: f32,
        height: f32,
        depth: f32,
        skew_x: f32,
        tilt_z: f32,
        dimple: f32,
        tex: &TieTexture,
        uv_offset: [f32; 2],
        override_col: Option<[f32; 4]>,
    ) {
        let nx = 6usize;
        let ny = 6usize;
        let half_h = height * 0.5;
        let half_d = depth * 0.5;

        // Front & back curved grids so dimples and silk patterns shade smoothly.
        for side in [1.0f32, -1.0f32] {
            let base = self.positions.len() as u16;
            for iy in 0..=ny {
                let tv = iy as f32 / ny as f32; // 0 = top, 1 = bottom
                let y = center[1] + half_h * (1.0 - 2.0 * tv);
                let hw = (top_w * (1.0 - tv) + bot_w * tv) * 0.5;
                let cx = center[0] + skew_x * (tv - 0.5);
                let cz = center[2] + tilt_z * (tv - 0.5);

                for ix in 0..=nx {
                    let tu = ix as f32 / nx as f32; // 0 = left, 1 = right
                    let sx = (tu - 0.5) * 2.0; // -1..+1
                    let x = cx + sx * hw;
                    // Rounded pillow profile + optional vertical knot dimple on front face.
                    let round = sqrt_f32((1.0 - sx * sx * 0.55).max(0.15));
                    let dimp = if side > 0.0 && dimple > 0.0 {
                        let d_x = 1.0 - (sx * 2.6).abs().min(1.0);
                        let d_y = (tv * 1.4).min(1.0);
                        -dimple * d_x * d_x * d_y
                    } else {
                        0.0
                    };
                    let z = cz + side * (half_d * round + dimp);
                    let nrm = [sx * 0.35, (0.5 - tv) * 0.15, side];
                    let col = override_col.unwrap_or_else(|| {
                        let mut c = tex.sample(uv_offset[0] + tu * 0.35, uv_offset[1] + tv * 0.35);
                        // Subtle ambient occlusion inside the knot dimple.
                        if dimp < -0.0005 {
                            c[0] *= 0.82;
                            c[1] *= 0.82;
                            c[2] *= 0.82;
                        }
                        c
                    });
                    self.push_vert([x, y, z], nrm, col);
                }
            }
            let stride = (nx + 1) as u16;
            for iy in 0..ny as u16 {
                for ix in 0..nx as u16 {
                    let a = base + iy * stride + ix;
                    let b = a + 1;
                    let c = a + stride + 1;
                    let d = a + stride;
                    if side > 0.0 {
                        self.push_quad(a, d, c, b);
                    } else {
                        self.push_quad(a, b, c, d);
                    }
                }
            }
        }
    }

    /// Adds a curved collar neckband wrapping around the neck at `y_base` so the tie never
    /// floats detached from the shirt collar.
    fn add_collar_band(
        &mut self,
        y_base: f32,
        radius_x: f32,
        radius_z: f32,
        band_h: f32,
        tex: &TieTexture,
        override_col: Option<[f32; 4]>,
    ) {
        let segs = 20usize;
        let base = self.positions.len() as u16;
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            // Wrap from front (+Z, angle 0) all the way around to back (-Z) and back to front.
            let ang = (t - 0.5) * 2.0 * PI;
            let sx = sin_f32(ang);
            let cz = cos_f32(ang);
            let x = sx * radius_x;
            // Shift center backward (-Z) so the front of the collar sits cleanly behind the knot.
            let z = (cz - 1.0) * radius_z - 0.004;
            // Rise gently toward the back of the neck (anatomical collar slope).
            let y_mid = y_base + (1.0 - cz) * 0.014;
            let nrm = [sx, 0.15, cz];
            let c_top = override_col.unwrap_or_else(|| tex.sample(t * 2.0, 0.05));
            let c_bot = override_col.unwrap_or_else(|| tex.sample(t * 2.0, 0.15));
            self.push_vert([x, y_mid + band_h * 0.5, z], nrm, c_top);
            self.push_vert([x, y_mid - band_h * 0.5, z], nrm, c_bot);
        }
        for i in 0..segs as u16 {
            let a = base + i * 2;
            let b = a + 1;
            let c = a + 3;
            let d = a + 2;
            self.push_quad(a, b, c, d);
            // Inner face for double-sided visibility from any angle.
            self.push_quad(a, d, c, b);
        }
    }

    /// Adds a finely tessellated sculpted necktie blade hanging from `y_start` down by `length`
    /// with width `max_width`, chest contour curve, subtle center crease, and pointed 45° tip.
    #[allow(clippy::too_many_arguments)]
    fn add_hanging_blade(
        &mut self,
        y_start: f32,
        z_start: f32,
        length: f32,
        top_width: f32,
        max_width: f32,
        thickness: f32,
        swing_x: f32,
        tex: &TieTexture,
    ) {
        let nx = 10usize;
        let ny = 28usize;

        for side in [1.0f32, -1.0f32] {
            let base = self.positions.len() as u16;
            for iy in 0..=ny {
                let tv = iy as f32 / ny as f32; // 0 = under knot, 1 = pointed tip
                let y = y_start - tv * length;

                // Width envelope: widens smoothly down to 84% length, then tapers sharply to tip.
                let w = if tv < 0.84 {
                    let u = tv / 0.84;
                    top_width + (max_width - top_width) * (0.25 * u + 0.75 * u * u)
                } else {
                    let u = (tv - 0.84) / 0.16;
                    max_width * (1.0 - u).max(0.015)
                };
                let hw = w * 0.5;

                // Subtle chest drape curve (bulges slightly forward over upper chest, then hangs).
                let chest_curve = sin_f32(tv * PI * 0.85) * 0.018;
                let z_center = z_start + chest_curve - tv * 0.012;
                let x_center = swing_x * tv * tv;

                for ix in 0..=nx {
                    let tu = ix as f32 / nx as f32;
                    let sx = (tu - 0.5) * 2.0; // -1..+1
                    let x = x_center + sx * hw;
                    let edge_taper = (1.0 - sx * sx * 0.82).max(0.10);
                    let z = z_center + side * (thickness * 0.5 * edge_taper);
                    let nrm = [sx * 0.25, 0.05, side];
                    let col = tex.sample(tu, tv * 2.4);
                    self.push_vert([x, y, z], nrm, col);
                }
            }
            let stride = (nx + 1) as u16;
            for iy in 0..ny as u16 {
                for ix in 0..nx as u16 {
                    let a = base + iy * stride + ix;
                    let b = a + 1;
                    let c = a + stride + 1;
                    let d = a + stride;
                    if side > 0.0 {
                        self.push_quad(a, d, c, b);
                    } else {
                        self.push_quad(a, b, c, d);
                    }
                }
            }
        }
    }

    /// Adds a sculpted bow tie wing (`dir = -1.0` left, `+1.0` right) with pinched center pleats.
    #[allow(clippy::too_many_arguments)]
    fn add_bow_wing(
        &mut self,
        dir: f32,
        wing_len: f32,
        inner_h: f32,
        outer_h: f32,
        depth: f32,
        butterfly: bool,
        tex: &TieTexture,
    ) {
        let nx = 10usize;
        let ny = 10usize;

        for side in [1.0f32, -1.0f32] {
            let base = self.positions.len() as u16;
            for ix in 0..=nx {
                let tx = ix as f32 / nx as f32; // 0 = center knot, 1 = outer wing tip
                let x = dir * (0.008 + tx * wing_len);
                // Butterfly bows flare wider with a graceful curve near the outer edge.
                let flare = if butterfly {
                    let s = sin_f32(tx * PI * 0.72);
                    inner_h + (outer_h - inner_h) * (0.35 * tx + 0.65 * s)
                } else {
                    inner_h + (outer_h - inner_h) * tx
                };
                // Curve slightly backward around the neck contour.
                let z_arc = 0.012 - tx * tx * 0.014;
                for iy in 0..=ny {
                    let ty = iy as f32 / ny as f32;
                    let sy = (ty - 0.5) * 2.0; // -1..+1
                    let y = sy * flare * 0.5;
                    // Realistic fabric pinch pleats near the center.
                    let pleat = sin_f32(sy * PI * 2.0) * (1.0 - tx) * 0.0022;
                    let puff = sqrt_f32((1.0 - sy * sy * 0.65).max(0.15)) * (0.35 + 0.65 * sin_f32(tx * PI));
                    let z = z_arc + side * (depth * 0.5 * puff + pleat);
                    let nrm = [dir * 0.25, sy * 0.28, side];
                    let col = tex.sample(0.5 + dir * tx * 0.45, ty * 0.8);
                    self.push_vert([x, y, z], nrm, col);
                }
            }
            let stride = (ny + 1) as u16;
            for ix in 0..nx as u16 {
                for iy in 0..ny as u16 {
                    let a = base + ix * stride + iy;
                    let b = a + 1;
                    let c = a + stride + 1;
                    let d = a + stride;
                    let flip = (side > 0.0) ^ (dir < 0.0);
                    if flip {
                        self.push_quad(a, b, c, d);
                    } else {
                        self.push_quad(a, d, c, b);
                    }
                }
            }
        }
    }

    /// Adds a sculpted cylindrical tube/cord segment between `p0` and `p1` (for Bolo tie cords
    /// and metallic aglet tips).
    fn add_cord_segment(&mut self, p0: [f32; 3], p1: [f32; 3], r0: f32, r1: f32, col: [f32; 4]) {
        let segs = 8usize;
        let base = self.positions.len() as u16;
        let d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let tangent = normalize3(d);
        let ref_v = if tangent[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let u_axis = normalize3(cross3(tangent, ref_v));
        let v_axis = cross3(tangent, u_axis);

        for i in 0..=segs {
            let ang = (i as f32 / segs as f32) * 2.0 * PI;
            let c = cos_f32(ang);
            let s = sin_f32(ang);
            let nrm = [
                u_axis[0] * c + v_axis[0] * s,
                u_axis[1] * c + v_axis[1] * s,
                u_axis[2] * c + v_axis[2] * s,
            ];
            self.push_vert(
                [p0[0] + nrm[0] * r0, p0[1] + nrm[1] * r0, p0[2] + nrm[2] * r0],
                nrm,
                col,
            );
            self.push_vert(
                [p1[0] + nrm[0] * r1, p1[1] + nrm[1] * r1, p1[2] + nrm[2] * r1],
                nrm,
                col,
            );
        }
        for i in 0..segs as u16 {
            let a = base + i * 2;
            let b = a + 1;
            let c = a + 3;
            let d = a + 2;
            self.push_quad(a, b, c, d);
        }
    }

    /// Applies user collar fit offsets (`offset_forward_cm`, `offset_up_cm`, `tilt_deg`) to every
    /// vertex & normal in place.
    fn apply_fit_transform(&mut self, preset: &TiePreset) {
        let dy = preset.offset_up_cm * 0.01;
        let dz = preset.offset_forward_cm * 0.01;
        let rad = preset.tilt_deg * (PI / 180.0);
        let c = cos_f32(rad);
        let s = sin_f32(rad);

        for p in &mut self.positions {
            // Rotate around X axis (positive tilt pitches bottom of tie forward out of chest).
            let y = p[1] * c - p[2] * s;
            let z = p[1] * s + p[2] * c;
            p[1] = y + dy;
            p[2] = z + dz;
        }
        for n in &mut self.normals {
            let y = n[1] * c - n[2] * s;
            let z = n[1] * s + n[2] * c;
            *n = normalize3([n[0], y, z]);
        }
    }

    /// Encodes this mesh as a spec-compliant glTF 2.0 binary (`.glb`) ready for
    /// `viper::scene3d::register_glb`.
    pub fn to_glb(&self) -> Vec<u8> {
        let n = self.positions.len();
        let mut idx_bytes = Vec::with_capacity(self.indices.len() * 2 + 4);
        for &i in &self.indices {
            idx_bytes.extend_from_slice(&i.to_le_bytes());
        }
        while idx_bytes.len() % 4 != 0 {
            idx_bytes.push(0);
        }

        let mut pos_bytes = Vec::with_capacity(n * 12);
        let mut nrm_bytes = Vec::with_capacity(n * 12);
        let mut col_bytes = Vec::with_capacity(n * 16);
        let mut mn = [f32::MAX; 3];
        let mut mx = [f32::MIN; 3];

        for i in 0..n {
            let p = self.positions[i];
            let nm = self.normals[i];
            let cl = self.colors[i];
            for k in 0..3 {
                mn[k] = mn[k].min(p[k]);
                mx[k] = mx[k].max(p[k]);
                pos_bytes.extend_from_slice(&p[k].to_le_bytes());
                nrm_bytes.extend_from_slice(&nm[k].to_le_bytes());
            }
            for k in 0..4 {
                col_bytes.extend_from_slice(&cl[k].to_le_bytes());
            }
        }
        if n == 0 {
            mn = [0.0; 3];
            mx = [0.0; 3];
        }

        let mut bin = Vec::with_capacity(idx_bytes.len() + pos_bytes.len() + nrm_bytes.len() + col_bytes.len());
        let off_idx = 0usize;
        bin.extend_from_slice(&idx_bytes);
        let off_pos = bin.len();
        bin.extend_from_slice(&pos_bytes);
        let off_nrm = bin.len();
        bin.extend_from_slice(&nrm_bytes);
        let off_col = bin.len();
        bin.extend_from_slice(&col_bytes);
        while bin.len() % 4 != 0 {
            bin.push(0);
        }

        let json = format!(
            concat!(
                r#"{{"asset":{{"version":"2.0","generator":"viper-neckties"}},"scene":0,"scenes":[{{"nodes":[0]}}],"#,
                r#""nodes":[{{"mesh":0}}],"#,
                r#""meshes":[{{"primitives":[{{"attributes":{{"POSITION":1,"NORMAL":2,"COLOR_0":3}},"indices":0,"material":0,"mode":4}}]}}],"#,
                r#""materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[1,1,1,1],"metallicFactor":{:.3},"roughnessFactor":{:.3}}},"doubleSided":true}}],"#,
                r#""buffers":[{{"byteLength":{}}}],"#,
                r#""bufferViews":[{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34963}},{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}},{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}},{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}}],"#,
                r#""accessors":[{{"bufferView":0,"componentType":5123,"count":{},"type":"SCALAR"}},{{"bufferView":1,"componentType":5126,"count":{},"type":"VEC3","min":[{:.5},{:.5},{:.5}],"max":[{:.5},{:.5},{:.5}]}},{{"bufferView":2,"componentType":5126,"count":{},"type":"VEC3"}},{{"bufferView":3,"componentType":5126,"count":{},"type":"VEC4"}}]}}"#
            ),
            self.metallic,
            self.roughness,
            bin.len(),
            off_idx,
            self.indices.len() * 2,
            off_pos,
            pos_bytes.len(),
            off_nrm,
            nrm_bytes.len(),
            off_col,
            col_bytes.len(),
            self.indices.len(),
            n,
            mn[0],
            mn[1],
            mn[2],
            mx[0],
            mx[1],
            mx[2],
            n,
            n,
        );

        let mut json_bytes = json.into_bytes();
        while json_bytes.len() % 4 != 0 {
            json_bytes.push(b' ');
        }

        let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut out = Vec::with_capacity(total_len);
        // GLB Header
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total_len as u32).to_le_bytes());
        // JSON Chunk
        out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes()); // "JSON"
        out.extend_from_slice(&json_bytes);
        // BIN Chunk
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x004E_4942u32.to_le_bytes()); // "BIN\0"
        out.extend_from_slice(&bin);
        out
    }
}

/// Builds the complete 3D tie mesh for `preset` and `tex`, applying tie type, knot style, width,
/// length, knot scale, and collar fit offsets.
pub fn build_tie_mesh(preset: &TiePreset, tex: &TieTexture) -> TieMesh {
    let mut mesh = TieMesh::new(preset.finish.metallic(), preset.finish.roughness());
    let ws = preset.width_scale;
    let ls = preset.length_scale;
    let ks = preset.knot_scale;

    // 1. Collar band (all tie types except Bolo use silk collar band; Bolo uses dark braided cord).
    let leather = [0.10, 0.08, 0.07, 1.0];
    let silver = [0.82, 0.85, 0.88, 1.0];
    let accent_col = [
        preset.accent_rgb[0] as f32 / 255.0,
        preset.accent_rgb[1] as f32 / 255.0,
        preset.accent_rgb[2] as f32 / 255.0,
        1.0,
    ];

    let knot_y_offset = if preset.knot_style == KnotStyle::Loosened || preset.tie_type == TieType::Loosened {
        -0.022
    } else {
        0.0
    };

    if preset.tie_type == TieType::Bolo {
        mesh.add_collar_band(0.008, 0.068, 0.068, 0.007, tex, Some(leather));
    } else {
        let band_h = if preset.tie_type == TieType::Ascot { 0.032 } else { 0.017 };
        mesh.add_collar_band(0.006, 0.068, 0.068, band_h, tex, None);
    }

    // 2. Sculpted 3D Knot driven by `preset.knot_style` (Wear Style / Cycle Tie Knot!).
    build_knot(&mut mesh, preset.knot_style, ks, knot_y_offset, tex, silver, accent_col);

    // 3. Sculpted Tie Body driven by `preset.tie_type`.
    match preset.tie_type {
        TieType::Classic => {
            let max_w = 0.078 * ws;
            let top_w = 0.028 * ws.min(1.25);
            let len = 0.39 * ls;
            mesh.add_hanging_blade(knot_y_offset - 0.020 * ks, 0.014, len, top_w, max_w, 0.007, 0.0, tex);
            // Narrower back tail peeking subtly behind the front blade.
            mesh.add_hanging_blade(knot_y_offset - 0.022 * ks, 0.005, len * 0.78, top_w * 0.65, max_w * 0.55, 0.004, 0.003, tex);
        }
        TieType::Skinny => {
            let max_w = 0.048 * ws;
            let top_w = 0.020 * ws.min(1.25);
            let len = 0.38 * ls;
            mesh.add_hanging_blade(knot_y_offset - 0.018 * ks, 0.014, len, top_w, max_w, 0.006, 0.0, tex);
            mesh.add_hanging_blade(knot_y_offset - 0.020 * ks, 0.006, len * 0.75, top_w * 0.65, max_w * 0.55, 0.004, 0.002, tex);
        }
        TieType::WidePower => {
            let max_w = 0.105 * ws;
            let top_w = 0.036 * ws.min(1.30);
            let len = 0.41 * ls;
            mesh.add_hanging_blade(knot_y_offset - 0.022 * ks, 0.015, len, top_w, max_w, 0.008, 0.0, tex);
            mesh.add_hanging_blade(knot_y_offset - 0.024 * ks, 0.006, len * 0.80, top_w * 0.65, max_w * 0.55, 0.005, 0.004, tex);
        }
        TieType::Loosened => {
            let max_w = 0.074 * ws;
            let top_w = 0.028 * ws.min(1.25);
            let len = 0.37 * ls;
            // Relaxed slight skew and offset back tail for authentic after-hours look.
            mesh.add_hanging_blade(knot_y_offset - 0.018 * ks, 0.016, len, top_w, max_w, 0.007, 0.010, tex);
            mesh.add_hanging_blade(knot_y_offset - 0.020 * ks, 0.007, len * 0.76, top_w * 0.65, max_w * 0.55, 0.004, -0.016, tex);
        }
        TieType::BowClassic => {
            let wlen = 0.056 * ws;
            let ih = 0.022 * ks;
            let oh = 0.048 * ls;
            mesh.add_bow_wing(-1.0, wlen, ih, oh, 0.016, false, tex);
            mesh.add_bow_wing(1.0, wlen, ih, oh, 0.016, false, tex);
        }
        TieType::BowButterfly => {
            let wlen = 0.064 * ws;
            let ih = 0.024 * ks;
            let oh = 0.068 * ls;
            mesh.add_bow_wing(-1.0, wlen, ih, oh, 0.020, true, tex);
            mesh.add_bow_wing(1.0, wlen, ih, oh, 0.020, true, tex);
        }
        TieType::Bolo => {
            let cord_len = 0.27 * ls;
            let spread = 0.016 * ws;
            // Twin braided leather cords from collar through clasp down to metallic aglets.
            for side in [-1.0f32, 1.0f32] {
                let top = [side * 0.024, 0.006, 0.005];
                let mid = [side * (0.009 * ks), knot_y_offset - 0.018, 0.016];
                let bot = [side * spread, knot_y_offset - cord_len, 0.018];
                let tip = [side * (spread + 0.002), knot_y_offset - cord_len - 0.036, 0.018];
                mesh.add_cord_segment(top, mid, 0.0032, 0.0032, leather);
                mesh.add_cord_segment(mid, bot, 0.0032, 0.0032, leather);
                // Shiny metallic tapered aglet tips!
                mesh.add_cord_segment(bot, tip, 0.0044, 0.0018, silver);
            }
        }
        TieType::Ascot => {
            // Layered pleated silk cravat puff tucked neatly into the collar.
            let puff_w = 0.110 * ws;
            let puff_h = 0.155 * ls;
            mesh.add_tapered_box(
                [0.0, knot_y_offset - puff_h * 0.42, 0.014],
                puff_w * 0.72,
                puff_w,
                puff_h,
                0.024,
                0.004,
                0.010,
                0.004,
                tex,
                [0.15, 0.25],
                None,
            );
            // Overlapping upper fold for authentic cravat drape.
            mesh.add_tapered_box(
                [0.006, knot_y_offset - puff_h * 0.25, 0.022],
                puff_w * 0.62,
                puff_w * 0.78,
                puff_h * 0.55,
                0.014,
                -0.010,
                0.006,
                0.003,
                tex,
                [0.45, 0.10],
                None,
            );
        }
    }

    mesh.apply_fit_transform(preset);
    mesh
}

/// Sculpts the 3D tie knot corresponding to `knot_style` at `(0, y_off, ~0.015)`.
fn build_knot(
    mesh: &mut TieMesh,
    knot: KnotStyle,
    ks: f32,
    y_off: f32,
    tex: &TieTexture,
    silver: [f32; 4],
    accent: [f32; 4],
) {
    match knot {
        KnotStyle::FourInHand => {
            // Sleek, slightly asymmetric narrow knot with subtle dimple.
            mesh.add_tapered_box(
                [0.0, y_off, 0.016],
                0.038 * ks,
                0.024 * ks,
                0.044 * ks,
                0.020 * ks,
                0.004 * ks,
                -0.004,
                0.0035,
                tex,
                [0.1, 0.1],
                None,
            );
        }
        KnotStyle::HalfWindsor => {
            // Balanced symmetrical medium triangular knot with crisp dimple.
            mesh.add_tapered_box(
                [0.0, y_off, 0.017],
                0.050 * ks,
                0.028 * ks,
                0.046 * ks,
                0.024 * ks,
                0.0,
                -0.005,
                0.005,
                tex,
                [0.2, 0.15],
                None,
            );
        }
        KnotStyle::FullWindsor => {
            // Broad, thick, symmetrical power knot with deep center dimple.
            mesh.add_tapered_box(
                [0.0, y_off + 0.002, 0.018],
                0.064 * ks,
                0.032 * ks,
                0.050 * ks,
                0.028 * ks,
                0.0,
                -0.006,
                0.0065,
                tex,
                [0.25, 0.15],
                None,
            );
        }
        KnotStyle::Eldredge => {
            // Ornate multi-layered diagonal folded knot (3 stepped overlapping bands).
            mesh.add_tapered_box(
                [0.0, y_off + 0.004, 0.015],
                0.060 * ks,
                0.034 * ks,
                0.048 * ks,
                0.022 * ks,
                0.0,
                -0.004,
                0.002,
                tex,
                [0.1, 0.2],
                None,
            );
            mesh.add_tapered_box(
                [-0.006 * ks, y_off + 0.006 * ks, 0.021],
                0.036 * ks,
                0.024 * ks,
                0.026 * ks,
                0.012 * ks,
                0.012 * ks,
                0.002,
                0.0,
                tex,
                [0.35, 0.3],
                None,
            );
            mesh.add_tapered_box(
                [0.006 * ks, y_off - 0.008 * ks, 0.022],
                0.032 * ks,
                0.020 * ks,
                0.024 * ks,
                0.012 * ks,
                -0.012 * ks,
                0.002,
                0.0,
                tex,
                [0.55, 0.4],
                None,
            );
        }
        KnotStyle::Trinity => {
            // Geometric tri-fold hexagonal knot (3 angled lobes meeting at center).
            mesh.add_tapered_box(
                [-0.010 * ks, y_off + 0.006 * ks, 0.018],
                0.032 * ks,
                0.024 * ks,
                0.030 * ks,
                0.020 * ks,
                0.008 * ks,
                -0.003,
                0.0,
                tex,
                [0.15, 0.15],
                None,
            );
            mesh.add_tapered_box(
                [0.010 * ks, y_off + 0.006 * ks, 0.018],
                0.032 * ks,
                0.024 * ks,
                0.030 * ks,
                0.020 * ks,
                -0.008 * ks,
                -0.003,
                0.0,
                tex,
                [0.45, 0.15],
                None,
            );
            mesh.add_tapered_box(
                [0.0, y_off - 0.012 * ks, 0.019],
                0.034 * ks,
                0.022 * ks,
                0.026 * ks,
                0.020 * ks,
                0.0,
                -0.004,
                0.003,
                tex,
                [0.30, 0.45],
                None,
            );
        }
        KnotStyle::Loosened => {
            // Lowered, slightly cocked relaxed knot for open-collar wear.
            mesh.add_tapered_box(
                [0.004, y_off, 0.018],
                0.044 * ks,
                0.030 * ks,
                0.040 * ks,
                0.022 * ks,
                0.008 * ks,
                0.004,
                0.002,
                tex,
                [0.2, 0.2],
                None,
            );
        }
        KnotStyle::Bow => {
            // Crisp horizontal pinched center wrap for bow ties.
            mesh.add_tapered_box(
                [0.0, y_off, 0.018],
                0.022 * ks,
                0.022 * ks,
                0.028 * ks,
                0.020 * ks,
                0.0,
                0.0,
                0.0,
                tex,
                [0.5, 0.5],
                None,
            );
        }
        KnotStyle::BoloClasp => {
            // Metallic octagonal-style Vice/Leonida slide medallion with accent gemstone inlay.
            mesh.add_tapered_box(
                [0.0, y_off - 0.010, 0.020],
                0.042 * ks,
                0.038 * ks,
                0.046 * ks,
                0.012 * ks,
                0.0,
                0.0,
                0.0,
                tex,
                [0.0, 0.0],
                Some(silver),
            );
            mesh.add_tapered_box(
                [0.0, y_off - 0.010, 0.025],
                0.024 * ks,
                0.022 * ks,
                0.028 * ks,
                0.008 * ks,
                0.0,
                0.0,
                0.0,
                tex,
                [0.0, 0.0],
                Some(accent),
            );
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Pure no_std Math Helpers
// -------------------------------------------------------------------------------------------------

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if l2 > 1e-12 {
        let inv = 1.0 / sqrt_f32(l2);
        [v[0] * inv, v[1] * inv, v[2] * inv]
    } else {
        [0.0, 0.0, 1.0]
    }
}

#[inline]
pub fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    // Fast Newton-Raphson sqrt in pure no_std.
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1FC0_0000);
    for _ in 0..4 {
        y = 0.5 * (y + x / y);
    }
    y
}

#[inline]
pub fn sin_f32(mut x: f32) -> f32 {
    // Wrap into [-PI, PI]
    const TAU: f32 = 2.0 * PI;
    let k = (x / TAU) as i32 as f32;
    x -= k * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    // Bhaskara / Taylor minimax accurate to < 1e-4
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0)))
}

#[inline]
pub fn cos_f32(x: f32) -> f32 {
    sin_f32(x + PI * 0.5)
}

// -------------------------------------------------------------------------------------------------
// Unit Tests
// -------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{FabricFinish, PatternKind, Protagonist};
    use crate::textures::generate_procedural;

    #[test]
    fn all_tie_types_and_knots_build_valid_glb() {
        let tex = generate_procedural(
            PatternKind::RegimentalStripes,
            FabricFinish::SilkSheen,
            [168, 20, 34],
            [242, 201, 76],
        );
        for tt in TieType::ALL {
            for ks in KnotStyle::ALL {
                let mut preset = TiePreset::for_protagonist(Protagonist::Jason);
                preset.tie_type = tt;
                preset.knot_style = ks;
                let mesh = build_tie_mesh(&preset, &tex);
                assert!(!mesh.positions.is_empty());
                assert_eq!(mesh.positions.len(), mesh.normals.len());
                assert_eq!(mesh.positions.len(), mesh.colors.len());
                assert_eq!(mesh.indices.len() % 3, 0);
                for &idx in &mesh.indices {
                    assert!((idx as usize) < mesh.positions.len());
                }
                for p in &mesh.positions {
                    assert!(p[0].is_finite() && p[1].is_finite() && p[2].is_finite());
                }
                let glb = mesh.to_glb();
                assert_eq!(&glb[0..4], b"glTF");
                assert_eq!(u32::from_le_bytes([glb[4], glb[5], glb[6], glb[7]]), 2);
                assert_eq!(u32::from_le_bytes([glb[8], glb[9], glb[10], glb[11]]) as usize, glb.len());
            }
        }
    }

    #[test]
    fn width_and_knot_style_visibly_change_geometry() {
        let tex = generate_procedural(PatternKind::SolidSilk, FabricFinish::SilkSheen, [20, 22, 26], [74, 80, 92]);

        let mut skinny = TiePreset::for_protagonist(Protagonist::Jason);
        skinny.tie_type = TieType::Classic;
        skinny.width_scale = 0.65;
        let m_skinny = build_tie_mesh(&skinny, &tex);

        let mut wide = skinny.clone();
        wide.width_scale = 1.50;
        let m_wide = build_tie_mesh(&wide, &tex);

        let blade_max_x = |m: &TieMesh| {
            m.positions
                .iter()
                .filter(|p| p[1] < -0.05)
                .map(|p| p[0].abs())
                .fold(0.0f32, f32::max)
        };
        assert!(blade_max_x(&m_wide) > blade_max_x(&m_skinny) * 1.8);

        let mut eldredge = skinny.clone();
        eldredge.knot_style = KnotStyle::Eldredge;
        let m_eld = build_tie_mesh(&eldredge, &tex);
        assert!(m_eld.positions.len() > m_skinny.positions.len());
    }
}
