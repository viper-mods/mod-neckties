//! Configuration, presets, curated palettes, clamping, and persistent serialization for
//! `viper-neckties`.
//!
//! Pure `#![no_std]` + `alloc` — 100% host unit-testable without a live game process.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use viper::Game;

// -------------------------------------------------------------------------------------------------
// Geometry & Fit Safety Bounds
// -------------------------------------------------------------------------------------------------

pub const WIDTH_MIN: f32 = 0.55;
pub const WIDTH_MAX: f32 = 1.60;
pub const WIDTH_STEP: f32 = 0.05;

pub const LENGTH_MIN: f32 = 0.70;
pub const LENGTH_MAX: f32 = 1.30;
pub const LENGTH_STEP: f32 = 0.05;

pub const KNOT_MIN: f32 = 0.70;
pub const KNOT_MAX: f32 = 1.45;
pub const KNOT_STEP: f32 = 0.05;

pub const OFFSET_FWD_MIN_CM: f32 = -4.0;
pub const OFFSET_FWD_MAX_CM: f32 = 6.0;
pub const OFFSET_UP_MIN_CM: f32 = -6.0;
pub const OFFSET_UP_MAX_CM: f32 = 6.0;
pub const OFFSET_STEP_CM: f32 = 0.25;

pub const TILT_MIN_DEG: f32 = -20.0;
pub const TILT_MAX_DEG: f32 = 25.0;
pub const TILT_STEP_DEG: f32 = 1.0;

// -------------------------------------------------------------------------------------------------
// Protagonist & Target Scope
// -------------------------------------------------------------------------------------------------

/// Protagonist preset slot (separate persistent tie presets for Jason and Lucia).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Protagonist {
    Jason,
    Lucia,
}

impl Protagonist {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Jason => "jason",
            Self::Lucia => "lucia",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Jason => "Jason",
            Self::Lucia => "Lucia",
        }
    }

    /// Default collar fit `(forward_cm, up_cm, tilt_deg)` tailored to each protagonist's torso
    /// and neck anatomy in GTA VI.
    pub const fn default_fit(self) -> (f32, f32, f32) {
        match self {
            Self::Jason => (0.25, 0.0, 2.0),
            Self::Lucia => (0.0, -0.5, 4.0),
        }
    }
}

/// Which ped the user is currently editing / equipping.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetScope {
    CurrentPlayer,
    Jason,
    Lucia,
    NearestNpc,
}

impl TargetScope {
    pub const ALL: [Self; 4] = [Self::CurrentPlayer, Self::Jason, Self::Lucia, Self::NearestNpc];

    pub const fn label(self) -> &'static str {
        match self {
            Self::CurrentPlayer => "Current Player",
            Self::Jason => "Jason",
            Self::Lucia => "Lucia",
            Self::NearestNpc => "Nearest NPC",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::CurrentPlayer => 0,
            Self::Jason => 1,
            Self::Lucia => 2,
            Self::NearestNpc => 3,
        }
    }

    pub const fn from_index(i: usize) -> Self {
        match i {
            1 => Self::Jason,
            2 => Self::Lucia,
            3 => Self::NearestNpc,
            _ => Self::CurrentPlayer,
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Tie Mode, Tie Type, Pattern, Fabric Finish & Render Engine
// -------------------------------------------------------------------------------------------------

/// Whether the active slot uses a sculpted procedural 3D tie or a native GTA VI wardrobe piece.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TieMode {
    #[default]
    Custom3D,
    NativeWardrobe,
}

impl TieMode {
    pub const ALL: [Self; 2] = [Self::Custom3D, Self::NativeWardrobe];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Custom3D => "custom",
            Self::NativeWardrobe => "native",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Custom3D => "Custom 3D Tie",
            Self::NativeWardrobe => "Native GTA VI Wardrobe",
        }
    }

    pub fn from_id(s: &str) -> Self {
        if s.eq_ignore_ascii_case("native") {
            Self::NativeWardrobe
        } else {
            Self::Custom3D
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Custom3D => 0,
            Self::NativeWardrobe => 1,
        }
    }
}

/// All 8 sculpted tie knot styles (cycled by KLa902's "Wear Style / Cycle Tie Knot" button).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KnotStyle {
    #[default]
    FourInHand,
    HalfWindsor,
    FullWindsor,
    Eldredge,
    Trinity,
    Loosened,
    Bow,
    BoloClasp,
}

impl KnotStyle {
    pub const ALL: [Self; 8] = [
        Self::FourInHand,
        Self::HalfWindsor,
        Self::FullWindsor,
        Self::Eldredge,
        Self::Trinity,
        Self::Loosened,
        Self::Bow,
        Self::BoloClasp,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::FourInHand => "four_in_hand",
            Self::HalfWindsor => "half_windsor",
            Self::FullWindsor => "full_windsor",
            Self::Eldredge => "eldredge",
            Self::Trinity => "trinity",
            Self::Loosened => "loosened",
            Self::Bow => "bow",
            Self::BoloClasp => "bolo_clasp",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::FourInHand => "Four-in-Hand",
            Self::HalfWindsor => "Half-Windsor",
            Self::FullWindsor => "Full Windsor",
            Self::Eldredge => "Eldredge (Layered)",
            Self::Trinity => "Trinity (Tri-Fold)",
            Self::Loosened => "Loosened / Open Collar",
            Self::Bow => "Bow Knot",
            Self::BoloClasp => "Bolo Medallion Clasp",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::FourInHand => 0,
            Self::HalfWindsor => 1,
            Self::FullWindsor => 2,
            Self::Eldredge => 3,
            Self::Trinity => 4,
            Self::Loosened => 5,
            Self::Bow => 6,
            Self::BoloClasp => 7,
        }
    }

    pub const fn from_index(i: usize) -> Self {
        match i % 8 {
            1 => Self::HalfWindsor,
            2 => Self::FullWindsor,
            3 => Self::Eldredge,
            4 => Self::Trinity,
            5 => Self::Loosened,
            6 => Self::Bow,
            7 => Self::BoloClasp,
            _ => Self::FourInHand,
        }
    }

    pub fn from_id(s: &str) -> Self {
        for k in Self::ALL {
            if k.id().eq_ignore_ascii_case(s.trim()) {
                return k;
            }
        }
        Self::FourInHand
    }

    /// Advances to the next knot style (used by the Wear Style / Cycle Tie Knot button).
    pub const fn next(self) -> Self {
        Self::from_index((self.index() + 1) % Self::ALL.len())
    }
}

/// Quick tie width presets (Skinny, Classic, Wide) mapped onto `width_scale`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WidthPreset {
    Skinny,
    Classic,
    Wide,
}

impl WidthPreset {
    pub const ALL: [Self; 3] = [Self::Skinny, Self::Classic, Self::Wide];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Skinny => "Skinny (0.70x)",
            Self::Classic => "Classic (1.00x)",
            Self::Wide => "Wide (1.35x)",
        }
    }

    pub const fn scale(self) -> f32 {
        match self {
            Self::Skinny => 0.70,
            Self::Classic => 1.00,
            Self::Wide => 1.35,
        }
    }

    pub fn nearest(width_scale: f32) -> Self {
        if width_scale < 0.85 {
            Self::Skinny
        } else if width_scale > 1.18 {
            Self::Wide
        } else {
            Self::Classic
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Skinny => Self::Classic,
            Self::Classic => Self::Wide,
            Self::Wide => Self::Skinny,
        }
    }
}

/// All 8 sculpted procedural 3D tie styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TieType {
    #[default]
    Classic,
    Skinny,
    WidePower,
    BowClassic,
    BowButterfly,
    Bolo,
    Loosened,
    Ascot,
}

impl TieType {
    pub const ALL: [Self; 8] = [
        Self::Classic,
        Self::Skinny,
        Self::WidePower,
        Self::BowClassic,
        Self::BowButterfly,
        Self::Bolo,
        Self::Loosened,
        Self::Ascot,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Skinny => "skinny",
            Self::WidePower => "wide_power",
            Self::BowClassic => "bow_classic",
            Self::BowButterfly => "bow_butterfly",
            Self::Bolo => "bolo",
            Self::Loosened => "loosened",
            Self::Ascot => "ascot",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic Four-in-Hand",
            Self::Skinny => "Skinny / Slim Tie",
            Self::WidePower => "Wide Power Tie",
            Self::BowClassic => "Bow Tie (Classic)",
            Self::BowButterfly => "Bow Tie (Butterfly)",
            Self::Bolo => "Bolo Tie (Vice Western)",
            Self::Loosened => "Loosened / After-Hours",
            Self::Ascot => "Ascot / Cravat",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Classic => 0,
            Self::Skinny => 1,
            Self::WidePower => 2,
            Self::BowClassic => 3,
            Self::BowButterfly => 4,
            Self::Bolo => 5,
            Self::Loosened => 6,
            Self::Ascot => 7,
        }
    }

    pub const fn from_index(i: usize) -> Self {
        match i {
            1 => Self::Skinny,
            2 => Self::WidePower,
            3 => Self::BowClassic,
            4 => Self::BowButterfly,
            5 => Self::Bolo,
            6 => Self::Loosened,
            7 => Self::Ascot,
            _ => Self::Classic,
        }
    }

    pub fn from_id(s: &str) -> Self {
        for t in Self::ALL {
            if t.id().eq_ignore_ascii_case(s.trim()) {
                return t;
            }
        }
        Self::Classic
    }

    /// Natural default knot style for this tie type.
    pub const fn default_knot(self) -> KnotStyle {
        match self {
            Self::Classic | Self::Skinny => KnotStyle::FourInHand,
            Self::WidePower => KnotStyle::FullWindsor,
            Self::BowClassic | Self::BowButterfly => KnotStyle::Bow,
            Self::Bolo => KnotStyle::BoloClasp,
            Self::Loosened => KnotStyle::Loosened,
            Self::Ascot => KnotStyle::HalfWindsor,
        }
    }
}

/// 9 procedural PBR silk/fabric patterns + Custom PNG/JPG texture file mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PatternKind {
    #[default]
    SolidSilk,
    RegimentalStripes,
    FinePinstripes,
    PolkaDots,
    TartanPlaid,
    CheckeredGingham,
    ViceSunset,
    Herringbone,
    Paisley,
    CustomTexture,
}

impl PatternKind {
    pub const ALL: [Self; 10] = [
        Self::SolidSilk,
        Self::RegimentalStripes,
        Self::FinePinstripes,
        Self::PolkaDots,
        Self::TartanPlaid,
        Self::CheckeredGingham,
        Self::ViceSunset,
        Self::Herringbone,
        Self::Paisley,
        Self::CustomTexture,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::SolidSilk => "solid",
            Self::RegimentalStripes => "regimental",
            Self::FinePinstripes => "pinstripe",
            Self::PolkaDots => "polka",
            Self::TartanPlaid => "tartan",
            Self::CheckeredGingham => "gingham",
            Self::ViceSunset => "vice_sunset",
            Self::Herringbone => "herringbone",
            Self::Paisley => "paisley",
            Self::CustomTexture => "custom_file",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SolidSilk => "Solid Silk",
            Self::RegimentalStripes => "Diagonal Regimental Stripes",
            Self::FinePinstripes => "Fine Pinstripes",
            Self::PolkaDots => "Polka Dots",
            Self::TartanPlaid => "Tartan / Plaid",
            Self::CheckeredGingham => "Checkered / Gingham",
            Self::ViceSunset => "Vice City Sunset Gradient",
            Self::Herringbone => "Herringbone Chevron",
            Self::Paisley => "Paisley Medallion",
            Self::CustomTexture => "Custom Texture (mods/ties/)",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::SolidSilk => 0,
            Self::RegimentalStripes => 1,
            Self::FinePinstripes => 2,
            Self::PolkaDots => 3,
            Self::TartanPlaid => 4,
            Self::CheckeredGingham => 5,
            Self::ViceSunset => 6,
            Self::Herringbone => 7,
            Self::Paisley => 8,
            Self::CustomTexture => 9,
        }
    }

    pub const fn from_index(i: usize) -> Self {
        match i {
            1 => Self::RegimentalStripes,
            2 => Self::FinePinstripes,
            3 => Self::PolkaDots,
            4 => Self::TartanPlaid,
            5 => Self::CheckeredGingham,
            6 => Self::ViceSunset,
            7 => Self::Herringbone,
            8 => Self::Paisley,
            9 => Self::CustomTexture,
            _ => Self::SolidSilk,
        }
    }

    pub fn from_id(s: &str) -> Self {
        for p in Self::ALL {
            if p.id().eq_ignore_ascii_case(s.trim()) {
                return p;
            }
        }
        Self::SolidSilk
    }
}

/// 4 PBR fabric surface finishes driving normal micro-weave and specular/roughness response.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FabricFinish {
    #[default]
    SilkSheen,
    MatteWool,
    SatinGloss,
    TexturedKnit,
}

impl FabricFinish {
    pub const ALL: [Self; 4] = [
        Self::SilkSheen,
        Self::MatteWool,
        Self::SatinGloss,
        Self::TexturedKnit,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::SilkSheen => "silk",
            Self::MatteWool => "wool",
            Self::SatinGloss => "satin",
            Self::TexturedKnit => "knit",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SilkSheen => "Silk Sheen",
            Self::MatteWool => "Matte Wool",
            Self::SatinGloss => "Satin Gloss",
            Self::TexturedKnit => "Textured Knit",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::SilkSheen => 0,
            Self::MatteWool => 1,
            Self::SatinGloss => 2,
            Self::TexturedKnit => 3,
        }
    }

    pub const fn from_index(i: usize) -> Self {
        match i {
            1 => Self::MatteWool,
            2 => Self::SatinGloss,
            3 => Self::TexturedKnit,
            _ => Self::SilkSheen,
        }
    }

    pub fn from_id(s: &str) -> Self {
        for f in Self::ALL {
            if f.id().eq_ignore_ascii_case(s.trim()) {
                return f;
            }
        }
        Self::SilkSheen
    }

    /// Roughness factor `[0.0..=1.0]` for PBR shading and `scene3d` glTF material output.
    pub const fn roughness(self) -> f32 {
        match self {
            Self::SilkSheen => 0.30,
            Self::MatteWool => 0.80,
            Self::SatinGloss => 0.15,
            Self::TexturedKnit => 0.64,
        }
    }

    /// Subtle metallic sheen factor for silk/satin highlights.
    pub const fn metallic(self) -> f32 {
        match self {
            Self::SilkSheen => 0.12,
            Self::MatteWool => 0.0,
            Self::SatinGloss => 0.24,
            Self::TexturedKnit => 0.03,
        }
    }
}

/// Rendering backend preference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RenderEngine {
    /// Prefer Native RAGE9 skinned clothing drawable; seamlessly fall back to `crSkeleton`-tracked
    /// `scene3d` PBR `.glb` if the current outfit refuses a carrier slot.
    #[default]
    AutoNativeFirst,
    /// Strictly Native RAGE9 skinned clothing drawable (works on VIctory, Vodka, LARP).
    NativeRage9Only,
    /// `crSkeleton`-tracked `scene3d` PBR `.glb` (works over bare chest / any collar on VIctory).
    SkeletonOverlay,
}

impl RenderEngine {
    pub const ALL: [Self; 3] = [
        Self::AutoNativeFirst,
        Self::NativeRage9Only,
        Self::SkeletonOverlay,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::AutoNativeFirst => "auto",
            Self::NativeRage9Only => "native_rage9",
            Self::SkeletonOverlay => "skeleton_overlay",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::AutoNativeFirst => "Auto (Native RAGE9 + Fallback)",
            Self::NativeRage9Only => "Native RAGE9 Skinned Only",
            Self::SkeletonOverlay => "Skeleton 3D Overlay (Any Collar)",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::AutoNativeFirst => 0,
            Self::NativeRage9Only => 1,
            Self::SkeletonOverlay => 2,
        }
    }

    pub const fn from_index(i: usize) -> Self {
        match i {
            1 => Self::NativeRage9Only,
            2 => Self::SkeletonOverlay,
            _ => Self::AutoNativeFirst,
        }
    }

    pub fn from_id(s: &str) -> Self {
        for r in Self::ALL {
            if r.id().eq_ignore_ascii_case(s.trim()) {
                return r;
            }
        }
        Self::AutoNativeFirst
    }
}

// -------------------------------------------------------------------------------------------------
// 16 Curated Colors (+ Custom RGB Option)
// -------------------------------------------------------------------------------------------------

/// A curated silk/fabric color swatch with complementary default accent color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorSwatch {
    pub id: &'static str,
    pub name: &'static str,
    pub primary: [u8; 3],
    pub accent: [u8; 3],
}

pub const CURATED_COLORS: [ColorSwatch; 16] = [
    ColorSwatch { id: "obsidian", name: "Obsidian Black", primary: [20, 22, 26], accent: [74, 80, 92] },
    ColorSwatch { id: "crimson", name: "Crimson Red", primary: [168, 20, 34], accent: [242, 201, 76] },
    ColorSwatch { id: "vice_pink", name: "Vice Neon Pink", primary: [255, 46, 147], accent: [0, 240, 255] },
    ColorSwatch { id: "navy", name: "Deep Navy", primary: [19, 34, 69], accent: [212, 175, 55] },
    ColorSwatch { id: "royal", name: "Royal Blue", primary: [29, 78, 216], accent: [229, 231, 235] },
    ColorSwatch { id: "emerald", name: "Emerald Green", primary: [14, 107, 71], accent: [230, 195, 92] },
    ColorSwatch { id: "gold", name: "Gold Silk", primary: [201, 154, 46], accent: [42, 30, 10] },
    ColorSwatch { id: "burgundy", name: "Burgundy", primary: [107, 20, 43], accent: [217, 185, 120] },
    ColorSwatch { id: "ivory", name: "Ivory White", primary: [236, 232, 223], accent: [176, 166, 148] },
    ColorSwatch { id: "charcoal", name: "Charcoal Grey", primary: [56, 62, 72], accent: [148, 163, 184] },
    ColorSwatch { id: "sunset", name: "Sunset Orange", primary: [232, 93, 26], accent: [255, 209, 102] },
    ColorSwatch { id: "violet", name: "Violet Purple", primary: [91, 33, 182], accent: [244, 114, 182] },
    ColorSwatch { id: "teal", name: "Teal", primary: [13, 115, 119], accent: [126, 249, 255] },
    ColorSwatch { id: "mint", name: "Pastel Mint", primary: [123, 227, 192], accent: [19, 78, 74] },
    ColorSwatch { id: "champagne", name: "Champagne", primary: [227, 207, 168], accent: [140, 111, 66] },
    ColorSwatch { id: "coral", name: "Coral", primary: [242, 102, 89], accent: [255, 229, 217] },
];

/// Index `0..16` selects a curated color; index `16` indicates custom RGB values.
pub const COLOR_CUSTOM_INDEX: usize = CURATED_COLORS.len();

pub fn color_preset_index_from_id(id: &str) -> usize {
    if id.eq_ignore_ascii_case("custom") {
        return COLOR_CUSTOM_INDEX;
    }
    CURATED_COLORS
        .iter()
        .position(|c| c.id.eq_ignore_ascii_case(id.trim()))
        .unwrap_or(1) // Default: Crimson Red
}

pub fn color_preset_id(index: usize) -> &'static str {
    CURATED_COLORS.get(index).map_or("custom", |c| c.id)
}

pub fn color_preset_label(index: usize) -> &'static str {
    CURATED_COLORS.get(index).map_or("Custom RGB", |c| c.name)
}

// -------------------------------------------------------------------------------------------------
// TiePreset & Full Mod Configuration
// -------------------------------------------------------------------------------------------------

/// Complete specification of a tie worn by a protagonist or NPC.
#[derive(Clone, Debug, PartialEq)]
pub struct TiePreset {
    pub enabled: bool,
    pub mode: TieMode,
    pub tie_type: TieType,
    pub knot_style: KnotStyle,
    pub width_scale: f32,
    pub length_scale: f32,
    pub knot_scale: f32,
    pub offset_forward_cm: f32,
    pub offset_up_cm: f32,
    pub tilt_deg: f32,
    /// `0..16` = curated swatch, `16` = custom RGB.
    pub color_index: usize,
    pub primary_rgb: [u8; 3],
    pub accent_rgb: [u8; 3],
    pub pattern: PatternKind,
    pub finish: FabricFinish,
    /// Selected custom texture filename inside `mods/ties/` (empty = none).
    pub custom_texture: String,
    /// Native GTA VI wardrobe tie piece hash (`0` = none / auto-first).
    pub native_item_hash: u32,
    /// Native GTA VI wardrobe tie variant hash (`0` = default variant).
    pub native_variant_hash: u32,
    /// Rendering backend preference.
    pub render_engine: RenderEngine,
}

impl Default for TiePreset {
    fn default() -> Self {
        Self::for_protagonist(Protagonist::Jason)
    }
}

impl TiePreset {
    /// Clean, stylish default preset tailored to `who` (defaults `enabled = false` so installing
    /// the mod never hijacks a player's outfit unexpectedly until they enable or choose a tie!).
    pub fn for_protagonist(who: Protagonist) -> Self {
        let (fwd, up, tilt) = who.default_fit();
        let (swatch_idx, tie_type, pattern) = match who {
            Protagonist::Jason => (1, TieType::Classic, PatternKind::RegimentalStripes),
            Protagonist::Lucia => (2, TieType::Skinny, PatternKind::SolidSilk),
        };
        let swatch = CURATED_COLORS[swatch_idx];
        Self {
            enabled: false,
            mode: TieMode::Custom3D,
            tie_type,
            knot_style: tie_type.default_knot(),
            width_scale: 1.0,
            length_scale: 1.0,
            knot_scale: 1.0,
            offset_forward_cm: fwd,
            offset_up_cm: up,
            tilt_deg: tilt,
            color_index: swatch_idx,
            primary_rgb: swatch.primary,
            accent_rgb: swatch.accent,
            pattern,
            finish: FabricFinish::SilkSheen,
            custom_texture: String::new(),
            native_item_hash: 0,
            native_variant_hash: 0,
            render_engine: RenderEngine::AutoNativeFirst,
        }
    }

    /// Clamps every numeric slider and enum index into safe, finite ranges so malformed config
    /// files can never produce NaN vertices or out-of-bounds indices.
    pub fn sanitize(&mut self) {
        self.width_scale = clamp_finite(self.width_scale, WIDTH_MIN, WIDTH_MAX, 1.0);
        self.length_scale = clamp_finite(self.length_scale, LENGTH_MIN, LENGTH_MAX, 1.0);
        self.knot_scale = clamp_finite(self.knot_scale, KNOT_MIN, KNOT_MAX, 1.0);
        self.offset_forward_cm = clamp_finite(self.offset_forward_cm, OFFSET_FWD_MIN_CM, OFFSET_FWD_MAX_CM, 0.0);
        self.offset_up_cm = clamp_finite(self.offset_up_cm, OFFSET_UP_MIN_CM, OFFSET_UP_MAX_CM, 0.0);
        self.tilt_deg = clamp_finite(self.tilt_deg, TILT_MIN_DEG, TILT_MAX_DEG, 0.0);
        if self.color_index > COLOR_CUSTOM_INDEX {
            self.color_index = COLOR_CUSTOM_INDEX;
        }
        // Strip path traversal characters from custom texture names.
        if self.custom_texture.contains("..")
            || self.custom_texture.contains('/')
            || self.custom_texture.contains('\\')
            || self.custom_texture.len() > 128
        {
            self.custom_texture.clear();
        }
    }

    /// Applies curated color swatch `index` (setting both primary & complementary accent RGB).
    pub fn apply_color_swatch(&mut self, index: usize) {
        if let Some(sw) = CURATED_COLORS.get(index) {
            self.color_index = index;
            self.primary_rgb = sw.primary;
            self.accent_rgb = sw.accent;
        } else {
            self.color_index = COLOR_CUSTOM_INDEX;
        }
    }

    /// Resets fit offsets back to `who`'s calibrated anatomical defaults.
    pub fn reset_fit(&mut self, who: Protagonist) {
        let (fwd, up, tilt) = who.default_fit();
        self.width_scale = 1.0;
        self.length_scale = 1.0;
        self.knot_scale = 1.0;
        self.offset_forward_cm = fwd;
        self.offset_up_cm = up;
        self.tilt_deg = tilt;
    }

    /// Deterministic 64-bit FNV-1a fingerprint covering every visual/geometry parameter so the
    /// renderer only rebuilds meshes & textures when something actually changed.
    pub fn visual_fingerprint(&self) -> u64 {
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= b as u64;
                *h = h.wrapping_mul(0x0000_0100_0000_01B3);
            }
        };
        mix(&mut h, &[
            self.enabled as u8,
            self.mode.index() as u8,
            self.tie_type.index() as u8,
            self.knot_style.index() as u8,
            self.pattern.index() as u8,
            self.finish.index() as u8,
            self.render_engine.index() as u8,
        ]);
        mix(&mut h, &self.primary_rgb);
        mix(&mut h, &self.accent_rgb);
        mix(&mut h, &((self.width_scale * 1000.0) as i32).to_le_bytes());
        mix(&mut h, &((self.length_scale * 1000.0) as i32).to_le_bytes());
        mix(&mut h, &((self.knot_scale * 1000.0) as i32).to_le_bytes());
        mix(&mut h, &((self.offset_forward_cm * 100.0) as i32).to_le_bytes());
        mix(&mut h, &((self.offset_up_cm * 100.0) as i32).to_le_bytes());
        mix(&mut h, &((self.tilt_deg * 100.0) as i32).to_le_bytes());
        mix(&mut h, &self.native_item_hash.to_le_bytes());
        mix(&mut h, &self.native_variant_hash.to_le_bytes());
        mix(&mut h, self.custom_texture.as_bytes());
        h
    }

    /// Deterministic 64-bit fingerprint covering only texture-affecting fields (so resizing width
    /// or nudging offsets skips texture regeneration!).
    pub fn texture_fingerprint(&self) -> u64 {
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= b as u64;
                *h = h.wrapping_mul(0x0000_0100_0000_01B3);
            }
        };
        mix(&mut h, &[
            self.pattern.index() as u8,
            self.finish.index() as u8,
            self.tie_type.index() as u8,
        ]);
        mix(&mut h, &self.primary_rgb);
        mix(&mut h, &self.accent_rgb);
        mix(&mut h, self.custom_texture.as_bytes());
        h
    }

    /// Serializes this preset into flat key-value pairs prefixed by `prefix` (e.g. `"jason"`).
    pub fn to_kv_pairs(&self, prefix: &str) -> Vec<(String, String)> {
        let mut out = Vec::with_capacity(19);
        out.push((format!("{prefix}_enabled"), bool_str(self.enabled).to_string()));
        out.push((format!("{prefix}_mode"), self.mode.id().to_string()));
        out.push((format!("{prefix}_type"), self.tie_type.id().to_string()));
        out.push((format!("{prefix}_knot_style"), self.knot_style.id().to_string()));
        out.push((format!("{prefix}_width"), format!("{:.2}", self.width_scale)));
        out.push((format!("{prefix}_length"), format!("{:.2}", self.length_scale)));
        out.push((format!("{prefix}_knot"), format!("{:.2}", self.knot_scale)));
        out.push((format!("{prefix}_offset_fwd"), format!("{:.2}", self.offset_forward_cm)));
        out.push((format!("{prefix}_offset_up"), format!("{:.2}", self.offset_up_cm)));
        out.push((format!("{prefix}_tilt"), format!("{:.1}", self.tilt_deg)));
        out.push((format!("{prefix}_color"), color_preset_id(self.color_index).to_string()));
        out.push((format!("{prefix}_primary_rgb"), format_hex_rgb(self.primary_rgb)));
        out.push((format!("{prefix}_accent_rgb"), format_hex_rgb(self.accent_rgb)));
        out.push((format!("{prefix}_pattern"), self.pattern.id().to_string()));
        out.push((format!("{prefix}_finish"), self.finish.id().to_string()));
        out.push((format!("{prefix}_custom_tex"), self.custom_texture.clone()));
        out.push((format!("{prefix}_native_item"), format!("{:08X}", self.native_item_hash)));
        out.push((format!("{prefix}_native_variant"), format!("{:08X}", self.native_variant_hash)));
        out.push((format!("{prefix}_engine"), self.render_engine.id().to_string()));
        out
    }

    /// Loads fields from a string-key lookup closure `get(key) -> Option<String>`.
    pub fn load_from<F>(&mut self, prefix: &str, mut get: F)
    where
        F: FnMut(&str) -> Option<String>,
    {
        if let Some(v) = get(&format!("{prefix}_enabled")) {
            self.enabled = parse_bool(&v, self.enabled);
        }
        if let Some(v) = get(&format!("{prefix}_mode")) {
            self.mode = TieMode::from_id(&v);
        }
        if let Some(v) = get(&format!("{prefix}_type")) {
            self.tie_type = TieType::from_id(&v);
            self.knot_style = self.tie_type.default_knot();
        }
        if let Some(v) = get(&format!("{prefix}_knot_style")) {
            self.knot_style = KnotStyle::from_id(&v);
        }
        if let Some(v) = get(&format!("{prefix}_width")).and_then(|s| s.trim().parse::<f32>().ok()) {
            self.width_scale = v;
        }
        if let Some(v) = get(&format!("{prefix}_length")).and_then(|s| s.trim().parse::<f32>().ok()) {
            self.length_scale = v;
        }
        if let Some(v) = get(&format!("{prefix}_knot")).and_then(|s| s.trim().parse::<f32>().ok()) {
            self.knot_scale = v;
        }
        if let Some(v) = get(&format!("{prefix}_offset_fwd")).and_then(|s| s.trim().parse::<f32>().ok()) {
            self.offset_forward_cm = v;
        }
        if let Some(v) = get(&format!("{prefix}_offset_up")).and_then(|s| s.trim().parse::<f32>().ok()) {
            self.offset_up_cm = v;
        }
        if let Some(v) = get(&format!("{prefix}_tilt")).and_then(|s| s.trim().parse::<f32>().ok()) {
            self.tilt_deg = v;
        }
        if let Some(v) = get(&format!("{prefix}_color")) {
            let idx = color_preset_index_from_id(&v);
            self.apply_color_swatch(idx);
        }
        if let Some(v) = get(&format!("{prefix}_primary_rgb")).and_then(|s| parse_hex_rgb(&s)) {
            self.primary_rgb = v;
        }
        if let Some(v) = get(&format!("{prefix}_accent_rgb")).and_then(|s| parse_hex_rgb(&s)) {
            self.accent_rgb = v;
        }
        if let Some(v) = get(&format!("{prefix}_pattern")) {
            self.pattern = PatternKind::from_id(&v);
        }
        if let Some(v) = get(&format!("{prefix}_finish")) {
            self.finish = FabricFinish::from_id(&v);
        }
        if let Some(v) = get(&format!("{prefix}_custom_tex")) {
            self.custom_texture = v.trim().to_string();
        }
        if let Some(v) = get(&format!("{prefix}_native_item")).and_then(|s| parse_hex_u32(&s)) {
            self.native_item_hash = v;
        }
        if let Some(v) = get(&format!("{prefix}_native_variant")).and_then(|s| parse_hex_u32(&s)) {
            self.native_variant_hash = v;
        }
        if let Some(v) = get(&format!("{prefix}_engine")) {
            self.render_engine = RenderEngine::from_id(&v);
        }
        self.sanitize();
    }
}

/// Complete persistent mod configuration holding separate presets for Jason, Lucia, and Nearest NPC.
#[derive(Clone, Debug, PartialEq)]
pub struct NecktiesConfig {
    pub auto_reapply: bool,
    pub jason: TiePreset,
    pub lucia: TiePreset,
    pub npc: TiePreset,
}

impl Default for NecktiesConfig {
    fn default() -> Self {
        let mut npc = TiePreset::for_protagonist(Protagonist::Jason);
        npc.apply_color_swatch(3); // Deep Navy default for NPC gift ties
        Self {
            auto_reapply: true,
            jason: TiePreset::for_protagonist(Protagonist::Jason),
            lucia: TiePreset::for_protagonist(Protagonist::Lucia),
            npc,
        }
    }
}

impl NecktiesConfig {
    pub fn preset(&self, who: Protagonist) -> &TiePreset {
        match who {
            Protagonist::Jason => &self.jason,
            Protagonist::Lucia => &self.lucia,
        }
    }

    pub fn preset_mut(&mut self, who: Protagonist) -> &mut TiePreset {
        match who {
            Protagonist::Jason => &mut self.jason,
            Protagonist::Lucia => &mut self.lucia,
        }
    }

    pub fn load_from_settings(&mut self, g: &Game<'_>) {
        let s = g.settings();
        if let Some(v) = s.get_bool("auto_reapply") {
            self.auto_reapply = v;
        }
        self.jason.load_from("jason", |k| s.get(k));
        self.lucia.load_from("lucia", |k| s.get(k));
        self.npc.load_from("npc", |k| s.get(k));
    }

    pub fn save_to_settings(&self, g: &Game<'_>) -> viper::Result<()> {
        let s = g.settings();
        s.set("auto_reapply", self.auto_reapply)?;
        for (k, v) in self.jason.to_kv_pairs("jason") {
            s.set(&k, v.as_str())?;
        }
        for (k, v) in self.lucia.to_kv_pairs("lucia") {
            s.set(&k, v.as_str())?;
        }
        for (k, v) in self.npc.to_kv_pairs("npc") {
            s.set(&k, v.as_str())?;
        }
        s.save()
    }
}

// -------------------------------------------------------------------------------------------------
// Helpers
// -------------------------------------------------------------------------------------------------

#[inline]
pub fn clamp_finite(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { fallback }
}

const fn bool_str(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

pub fn parse_bool(s: &str, fallback: bool) -> bool {
    match s.trim() {
        "true" | "1" | "yes" | "on" | "TRUE" => true,
        "false" | "0" | "no" | "off" | "FALSE" => false,
        _ => fallback,
    }
}

pub fn format_hex_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

pub fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

pub fn parse_hex_u32(s: &str) -> Option<u32> {
    let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    if clean.is_empty() || clean.len() > 8 {
        return None;
    }
    u32::from_str_radix(clean, 16).ok()
}

// -------------------------------------------------------------------------------------------------
// Unit Tests
// -------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeMap;

    #[test]
    fn preset_roundtrip_and_sanitization() {
        let mut p = TiePreset::for_protagonist(Protagonist::Lucia);
        p.enabled = true;
        p.mode = TieMode::Custom3D;
        p.tie_type = TieType::Bolo;
        p.knot_style = KnotStyle::Eldredge;
        p.width_scale = 1.45;
        p.length_scale = 0.85;
        p.knot_scale = 1.30;
        p.offset_forward_cm = 1.75;
        p.offset_up_cm = -1.25;
        p.tilt_deg = 9.0;
        p.color_index = COLOR_CUSTOM_INDEX;
        p.primary_rgb = [18, 200, 155];
        p.accent_rgb = [255, 80, 190];
        p.pattern = PatternKind::ViceSunset;
        p.finish = FabricFinish::SatinGloss;
        p.custom_texture = "vice_silk.png".to_string();
        p.native_item_hash = 0x12AB_34CD;
        p.native_variant_hash = 0x44E2_1C90;
        p.render_engine = RenderEngine::SkeletonOverlay;

        let map: BTreeMap<String, String> = p.to_kv_pairs("lucia").into_iter().collect();
        let mut restored = TiePreset::for_protagonist(Protagonist::Lucia);
        restored.load_from("lucia", |k| map.get(k).cloned());

        assert_eq!(restored, p);
        assert_eq!(restored.visual_fingerprint(), p.visual_fingerprint());
    }

    #[test]
    fn sanitize_clamps_extreme_and_nan_values() {
        let mut p = TiePreset::default();
        p.width_scale = f32::NAN;
        p.length_scale = 99.0;
        p.knot_scale = -5.0;
        p.offset_forward_cm = 40.0;
        p.offset_up_cm = -40.0;
        p.tilt_deg = f32::INFINITY;
        p.color_index = 999;
        p.custom_texture = "../evil.png".to_string();
        p.sanitize();

        assert_eq!(p.width_scale, 1.0);
        assert_eq!(p.length_scale, LENGTH_MAX);
        assert_eq!(p.knot_scale, KNOT_MIN);
        assert_eq!(p.offset_forward_cm, OFFSET_FWD_MAX_CM);
        assert_eq!(p.offset_up_cm, OFFSET_UP_MIN_CM);
        assert_eq!(p.tilt_deg, 0.0);
        assert_eq!(p.color_index, COLOR_CUSTOM_INDEX);
        assert!(p.custom_texture.is_empty());
    }

    #[test]
    fn hex_rgb_and_u32_parsing() {
        assert_eq!(parse_hex_rgb("#FF2E93"), Some([255, 46, 147]));
        assert_eq!(parse_hex_rgb("132245"), Some([0x13, 0x22, 0x45]));
        assert_eq!(parse_hex_rgb("bad"), None);
        assert_eq!(format_hex_rgb([14, 107, 71]), "#0E6B47");
        assert_eq!(parse_hex_u32("0x5FC29285"), Some(0x5FC2_9285));
        assert_eq!(parse_hex_u32("5FC29285"), Some(0x5FC2_9285));
    }

    #[test]
    fn all_16_curated_colors_unique_and_valid() {
        assert_eq!(CURATED_COLORS.len(), 16);
        for (i, sw) in CURATED_COLORS.iter().enumerate() {
            assert_eq!(color_preset_index_from_id(sw.id), i);
            assert_eq!(color_preset_id(i), sw.id);
        }
    }
}
