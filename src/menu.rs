//! In-game VIper Menu (`MenuHandler`) for `viper-neckties`.
//!
//! Registered via `m.mod_menu(...)` so VIper Launcher automatically assigns a non-conflicting
//! `F5`–`F12` key in Key Bindings and supports controller navigation (L3+R3 / D-Pad / A / B).

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::menu::{Event, Menu, MenuHandler, Page, Row, RowValue};
use viper::{Game, Result};

use crate::config::{
    color_preset_label, FabricFinish, KnotStyle, PatternKind, Protagonist, TargetScope, TieMode,
    TiePreset, TieType, WidthPreset, COLOR_CUSTOM_INDEX, CURATED_COLORS, KNOT_MAX, KNOT_MIN,
    KNOT_STEP, LENGTH_MAX, LENGTH_MIN, LENGTH_STEP, OFFSET_FWD_MAX_CM, OFFSET_FWD_MIN_CM,
    OFFSET_STEP_CM, OFFSET_UP_MAX_CM, OFFSET_UP_MIN_CM, TILT_MAX_DEG, TILT_MIN_DEG,
    TILT_STEP_DEG, WIDTH_MAX, WIDTH_MIN, WIDTH_STEP,
};
use crate::renderer::TieRenderer;
use crate::wardrobe::{self, NATIVE_NECKWEAR};

const PAGE_MAIN: u32 = 1;
const PAGE_FIT: u32 = 2;
const PAGE_STYLE: u32 = 3;
const PAGE_CUSTOM_TEX: u32 = 4;
const PAGE_NATIVE: u32 = 5;
const PAGE_NPC: u32 = 6;

pub struct NecktiesMenu {
    state: Rc<RefCell<TieRenderer>>,
    scope: TargetScope,
}

impl NecktiesMenu {
    pub fn new(state: Rc<RefCell<TieRenderer>>) -> Self {
        Self {
            state,
            scope: TargetScope::CurrentPlayer,
        }
    }

    fn resolved_protagonist(&self, st: &TieRenderer) -> Protagonist {
        match self.scope {
            TargetScope::Jason => Protagonist::Jason,
            TargetScope::Lucia => Protagonist::Lucia,
            TargetScope::CurrentPlayer | TargetScope::NearestNpc => st.active_protagonist,
        }
    }

    fn current_preset<'a>(&self, st: &'a TieRenderer) -> &'a TiePreset {
        match self.scope {
            TargetScope::NearestNpc => &st.config.npc,
            TargetScope::Jason => &st.config.jason,
            TargetScope::Lucia => &st.config.lucia,
            TargetScope::CurrentPlayer => st.config.preset(st.active_protagonist),
        }
    }

    fn current_preset_mut<'a>(&self, st: &'a mut TieRenderer) -> &'a mut TiePreset {
        match self.scope {
            TargetScope::NearestNpc => &mut st.config.npc,
            TargetScope::Jason => &mut st.config.jason,
            TargetScope::Lucia => &mut st.config.lucia,
            TargetScope::CurrentPlayer => st.config.preset_mut(st.active_protagonist),
        }
    }

    fn save_quiet(&self, g: &Game<'_>, st: &TieRenderer) {
        let _ = st.config.save_to_settings(g);
    }

    fn main_page(&self, st: &TieRenderer) -> Page {
        let p = self.current_preset(st);
        let scope_opts: Vec<String> = TargetScope::ALL.iter().map(|s| s.label().to_string()).collect();
        let knot_opts: Vec<String> = KnotStyle::ALL.iter().map(|k| k.label().to_string()).collect();
        let type_opts: Vec<String> = TieType::ALL.iter().map(|t| t.label().to_string()).collect();
        let width_opts: Vec<String> = WidthPreset::ALL.iter().map(|w| w.label().to_string()).collect();
        let mode_opts: Vec<String> = TieMode::ALL.iter().map(|m| m.label().to_string()).collect();
        let wp_idx = match WidthPreset::nearest(p.width_scale) {
            WidthPreset::Skinny => 0,
            WidthPreset::Classic => 1,
            WidthPreset::Wide => 2,
        };

        let who_detail = match self.scope {
            TargetScope::CurrentPlayer => format!("Active: {}", st.active_protagonist.label()),
            TargetScope::NearestNpc => {
                if st.tracked_npc.is_some() { "NPC Bound".into() } else { "No NPC".into() }
            }
            _ => String::new(),
        };

        Page::new(
            PAGE_MAIN,
            "Neckties & Bow Ties",
            vec![
                Row::list("Editing Target", scope_opts, self.scope.index())
                    .id("target")
                    .detail(who_detail)
                    .description("Choose Jason, Lucia, Current Player, or Nearest NPC."),
                Row::toggle("Wear Tie", p.enabled)
                    .id("enabled")
                    .description("Toggle the tie on or off for the selected target."),
                Row::list("Wear Style (Tie Knot)", knot_opts, p.knot_style.index())
                    .id("knot_style")
                    .description("Change the sculpted tie knot (Four-in-Hand, Windsor, Eldredge, Trinity, Loosened, Bow, Bolo)."),
                Row::list("Tie Style", type_opts, p.tie_type.index())
                    .id("tie_type")
                    .description("Select one of 8 sculpted 3D tie silhouettes."),
                Row::list("Width Preset", width_opts, wp_idx)
                    .id("width_preset")
                    .detail(format!("{:.2}x", p.width_scale))
                    .description("Quick Skinny / Classic / Wide tie widths (fine-tune in Geometry & Fit)."),
                Row::list("Mode", mode_opts, p.mode.index())
                    .id("mode")
                    .description("Switch between Custom 3D Ties and Native GTA VI Wardrobe Neckwear."),
                Row::submenu("Geometry & Collar Fit")
                    .id("sub_fit")
                    .detail(format!("W {:.2}x / L {:.2}x", p.width_scale, p.length_scale))
                    .description("Live sliders for Width, Length, Knot Scale, Forward/Up offsets, and Tilt."),
                Row::submenu("Colors, Patterns & Fabrics")
                    .id("sub_style")
                    .detail(format!("{} / {}", color_preset_label(p.color_index), p.pattern.label()))
                    .description("16 curated colors, custom Primary/Accent RGB, 9 patterns, and 4 fabric finishes."),
                Row::submenu("Custom Textures (mods/ties/)")
                    .id("sub_tex")
                    .detail(if p.custom_texture.is_empty() { "None".into() } else { p.custom_texture.clone() })
                    .description("Load your own PNG, JPG, BMP, or TGA fabric texture from mods/ties/."),
                Row::submenu("Native GTA VI Wardrobe")
                    .id("sub_native")
                    .detail(format!("{} items", NATIVE_NECKWEAR.len()))
                    .description("Browse and equip GTA VI's built-in neck gaiters, chokers, chains & scarves."),
                Row::submenu("Nearest NPC & Settings")
                    .id("sub_npc")
                    .description("Equip or remove ties on the nearest NPC, auto-reapply, and save presets."),
            ],
        )
    }

    fn fit_page(&self, st: &TieRenderer) -> Page {
        let p = self.current_preset(st);
        Page::new(
            PAGE_FIT,
            "Geometry & Collar Fit",
            vec![
                Row::float("Tie Width", p.width_scale as f64, WIDTH_MIN as f64, WIDTH_MAX as f64, WIDTH_STEP as f64)
                    .id("width")
                    .description("Scale tie width from Skinny (0.55x) to Extra Wide (1.60x)."),
                Row::float("Tie Length", p.length_scale as f64, LENGTH_MIN as f64, LENGTH_MAX as f64, LENGTH_STEP as f64)
                    .id("length")
                    .description("Scale tie blade length (0.70x to 1.30x)."),
                Row::float("Knot Scale", p.knot_scale as f64, KNOT_MIN as f64, KNOT_MAX as f64, KNOT_STEP as f64)
                    .id("knot_scale")
                    .description("Scale knot size (0.70x to 1.45x)."),
                Row::float("Forward / Back (cm)", p.offset_forward_cm as f64, OFFSET_FWD_MIN_CM as f64, OFFSET_FWD_MAX_CM as f64, OFFSET_STEP_CM as f64)
                    .id("off_fwd")
                    .description("Nudge tie forward or back to sit flush on any shirt or jacket."),
                Row::float("Up / Down (cm)", p.offset_up_cm as f64, OFFSET_UP_MIN_CM as f64, OFFSET_UP_MAX_CM as f64, OFFSET_STEP_CM as f64)
                    .id("off_up")
                    .description("Adjust vertical collar placement."),
                Row::float("Collar Tilt (deg)", p.tilt_deg as f64, TILT_MIN_DEG as f64, TILT_MAX_DEG as f64, TILT_STEP_DEG as f64)
                    .id("tilt")
                    .description("Pitch tie blade forward or back over the chest."),
                Row::action("Reset Fit to Defaults")
                    .id("reset_fit")
                    .description("Restore calibrated anatomical fit for this protagonist."),
            ],
        )
    }

    fn style_page(&self, st: &TieRenderer) -> Page {
        let p = self.current_preset(st);
        let mut color_opts: Vec<String> = CURATED_COLORS.iter().map(|c| c.name.to_string()).collect();
        color_opts.push("Custom RGB".to_string());
        let pat_opts: Vec<String> = PatternKind::ALL.iter().map(|k| k.label().to_string()).collect();
        let fin_opts: Vec<String> = FabricFinish::ALL.iter().map(|f| f.label().to_string()).collect();

        Page::new(
            PAGE_STYLE,
            "Colors, Patterns & Fabrics",
            vec![
                Row::list("Color Swatch", color_opts, p.color_index)
                    .id("color_swatch")
                    .description("16 curated silk & Vice City swatches plus Custom RGB."),
                Row::list("Pattern", pat_opts, p.pattern.index())
                    .id("pattern")
                    .description("9 procedural fabric patterns or Custom Texture."),
                Row::list("Fabric Finish", fin_opts, p.finish.index())
                    .id("finish")
                    .description("Silk Sheen, Matte Wool, Satin Gloss, or Textured Knit."),
                Row::int("Primary Red", p.primary_rgb[0] as i64, 0, 255, 8).id("pr"),
                Row::int("Primary Green", p.primary_rgb[1] as i64, 0, 255, 8).id("pg"),
                Row::int("Primary Blue", p.primary_rgb[2] as i64, 0, 255, 8).id("pb"),
                Row::int("Accent Red", p.accent_rgb[0] as i64, 0, 255, 8).id("ar"),
                Row::int("Accent Green", p.accent_rgb[1] as i64, 0, 255, 8).id("ag"),
                Row::int("Accent Blue", p.accent_rgb[2] as i64, 0, 255, 8).id("ab"),
            ],
        )
    }

    fn custom_tex_page(&self, st: &TieRenderer) -> Page {
        let active = &self.current_preset(st).custom_texture;
        let mut rows = vec![
            Row::action("Refresh mods/ties/ Folder")
                .id("tex_refresh")
                .description("Scan <game>/mods/ties/ for .png, .jpg, .bmp, and .tga textures."),
            Row::action("Clear Custom Texture")
                .id("tex_clear")
                .description("Switch back to procedural silk patterns."),
        ];
        if st.custom_textures.is_empty() {
            rows.push(
                Row::action("(No textures found in mods/ties/)")
                    .description("Drop any PNG, JPG, BMP, or TGA file into <game>/mods/ties/ and press Refresh."),
            );
        } else {
            for name in &st.custom_textures {
                rows.push(
                    Row::action(name.clone())
                        .marked(active == name)
                        .description("Apply this image file as the tie fabric texture."),
                );
            }
        }
        Page::new(PAGE_CUSTOM_TEX, "Custom Textures (mods/ties/)", rows)
    }

    fn native_page(&self, st: &TieRenderer) -> Page {
        let active_hash = self.current_preset(st).native_item_hash;
        let mut rows = Vec::with_capacity(NATIVE_NECKWEAR.len() + 1);
        rows.push(
            Row::action("Remove Native Neckwear")
                .id("native_remove")
                .description("Take off the currently equipped native GTA VI neckwear piece."),
        );
        for item in NATIVE_NECKWEAR {
            rows.push(
                Row::action(item.display_label())
                    .marked(active_hash == item.hash)
                    .detail(format!("{:08X}", item.hash))
                    .description("Equip this native GTA VI 1.0.2.1 wardrobe neckwear piece."),
            );
        }
        Page::new(PAGE_NATIVE, "Native GTA VI Wardrobe", rows)
    }

    fn npc_page(&self, st: &TieRenderer) -> Page {
        Page::new(
            PAGE_NPC,
            "Nearest NPC & Settings",
            vec![
                Row::action("Equip Current Tie on Nearest NPC")
                    .id("npc_equip")
                    .description("Copies your active tie preset onto the closest NPC within 15m."),
                Row::action("Remove Tie from Nearest NPC")
                    .id("npc_remove")
                    .description("Removes any custom or native tie from the tracked NPC."),
                Row::toggle("Auto-Reapply on Protagonist Switch", st.config.auto_reapply)
                    .id("auto_reapply")
                    .description("Automatically swap between Jason's and Lucia's saved tie presets."),
                Row::action("Save All Presets Now")
                    .id("save_now")
                    .description("Write Jason, Lucia, and NPC presets to settings.toml."),
            ],
        )
    }
}

fn replace_page_rows(menu: &mut Menu, updated: Page) {
    if let Some(pg) = menu.page_mut() {
        let sel = pg.selected();
        pg.set_rows(updated.rows);
        pg.select(sel);
    }
}

impl MenuHandler for NecktiesMenu {
    fn open(&mut self, g: &Game<'_>) -> Result<Page> {
        let mut st = self.state.borrow_mut();
        st.active_protagonist = TieRenderer::detect_protagonist(g);
        Ok(self.main_page(&st))
    }

    fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: Event) -> Result<()> {
        let row_id = event.row_id(menu);
        match event {
            Event::Selected { page: PAGE_MAIN, .. } => match row_id {
                Some("sub_fit") => {
                    let p = self.fit_page(&self.state.borrow());
                    menu.push(p);
                }
                Some("sub_style") => {
                    let p = self.style_page(&self.state.borrow());
                    menu.push(p);
                }
                Some("sub_tex") => {
                    let mut st = self.state.borrow_mut();
                    st.refresh_custom_textures();
                    let p = self.custom_tex_page(&st);
                    menu.push(p);
                }
                Some("sub_native") => {
                    let p = self.native_page(&self.state.borrow());
                    menu.push(p);
                }
                Some("sub_npc") => {
                    let p = self.npc_page(&self.state.borrow());
                    menu.push(p);
                }
                _ => {}
            },

            Event::Toggled { page: PAGE_MAIN, on, .. } if row_id == Some("enabled") => {
                let mut st = self.state.borrow_mut();
                let preset = self.current_preset_mut(&mut st);
                preset.enabled = on;
                if !on && preset.mode == TieMode::NativeWardrobe {
                    let h = preset.native_item_hash;
                    if let Ok(me) = g.player() {
                        let _ = wardrobe::remove_native_item(g, &me, h);
                    }
                }
                st.invalidate_all();
                self.save_quiet(g, &st);
            }

            Event::Changed { page: PAGE_MAIN, value: RowValue::List(idx), .. } => {
                let mut st = self.state.borrow_mut();
                match row_id {
                    Some("target") => {
                        self.scope = TargetScope::from_index(idx);
                        let updated = self.main_page(&st);
                        replace_page_rows(menu, updated);
                    }
                    Some("knot_style") => {
                        let knot = KnotStyle::from_index(idx);
                        let p = self.current_preset_mut(&mut st);
                        p.knot_style = knot;
                        p.enabled = true;
                        p.mode = TieMode::Custom3D;
                        st.invalidate_all();
                        self.save_quiet(g, &st);
                    }
                    Some("tie_type") => {
                        let tt = TieType::from_index(idx);
                        let p = self.current_preset_mut(&mut st);
                        p.tie_type = tt;
                        p.knot_style = tt.default_knot();
                        p.enabled = true;
                        p.mode = TieMode::Custom3D;
                        st.invalidate_all();
                        self.save_quiet(g, &st);
                        let updated = self.main_page(&st);
                        replace_page_rows(menu, updated);
                    }
                    Some("width_preset") => {
                        let wp = WidthPreset::ALL.get(idx).copied().unwrap_or(WidthPreset::Classic);
                        let p = self.current_preset_mut(&mut st);
                        p.width_scale = wp.scale();
                        p.enabled = true;
                        p.mode = TieMode::Custom3D;
                        st.invalidate_all();
                        self.save_quiet(g, &st);
                    }
                    Some("mode") => {
                        let mode = if idx == 1 { TieMode::NativeWardrobe } else { TieMode::Custom3D };
                        let p = self.current_preset_mut(&mut st);
                        p.mode = mode;
                        st.invalidate_all();
                        self.save_quiet(g, &st);
                    }
                    _ => {}
                }
            }

            Event::Changed { page: PAGE_FIT, value: RowValue::Float(v), .. } => {
                let mut st = self.state.borrow_mut();
                let p = self.current_preset_mut(&mut st);
                match row_id {
                    Some("width") => p.width_scale = v as f32,
                    Some("length") => p.length_scale = v as f32,
                    Some("knot_scale") => p.knot_scale = v as f32,
                    Some("off_fwd") => p.offset_forward_cm = v as f32,
                    Some("off_up") => p.offset_up_cm = v as f32,
                    Some("tilt") => p.tilt_deg = v as f32,
                    _ => {}
                }
                p.sanitize();
                st.invalidate_all();
                self.save_quiet(g, &st);
            }

            Event::Selected { page: PAGE_FIT, .. } if row_id == Some("reset_fit") => {
                let mut st = self.state.borrow_mut();
                let who = self.resolved_protagonist(&st);
                self.current_preset_mut(&mut st).reset_fit(who);
                st.invalidate_all();
                self.save_quiet(g, &st);
                let updated = self.fit_page(&st);
                replace_page_rows(menu, updated);
                let _ = g.notify("Tie fit reset to defaults");
            }

            Event::Changed { page: PAGE_STYLE, value, .. } => {
                let mut st = self.state.borrow_mut();
                let p = self.current_preset_mut(&mut st);
                let mut refresh = false;
                match (row_id, value) {
                    (Some("color_swatch"), RowValue::List(idx)) => {
                        p.apply_color_swatch(idx);
                        refresh = true;
                    }
                    (Some("pattern"), RowValue::List(idx)) => {
                        p.pattern = PatternKind::from_index(idx);
                    }
                    (Some("finish"), RowValue::List(idx)) => {
                        p.finish = FabricFinish::from_index(idx);
                    }
                    (Some("pr"), RowValue::Int(v)) => { p.primary_rgb[0] = v as u8; p.color_index = COLOR_CUSTOM_INDEX; }
                    (Some("pg"), RowValue::Int(v)) => { p.primary_rgb[1] = v as u8; p.color_index = COLOR_CUSTOM_INDEX; }
                    (Some("pb"), RowValue::Int(v)) => { p.primary_rgb[2] = v as u8; p.color_index = COLOR_CUSTOM_INDEX; }
                    (Some("ar"), RowValue::Int(v)) => { p.accent_rgb[0] = v as u8; p.color_index = COLOR_CUSTOM_INDEX; }
                    (Some("ag"), RowValue::Int(v)) => { p.accent_rgb[1] = v as u8; p.color_index = COLOR_CUSTOM_INDEX; }
                    (Some("ab"), RowValue::Int(v)) => { p.accent_rgb[2] = v as u8; p.color_index = COLOR_CUSTOM_INDEX; }
                    _ => {}
                }
                p.enabled = true;
                st.invalidate_all();
                self.save_quiet(g, &st);
                if refresh {
                    let updated = self.style_page(&st);
                    replace_page_rows(menu, updated);
                }
            }

            Event::Selected { page: PAGE_CUSTOM_TEX, row } => {
                let mut st = self.state.borrow_mut();
                if row_id == Some("tex_refresh") {
                    st.refresh_custom_textures();
                    let updated = self.custom_tex_page(&st);
                    replace_page_rows(menu, updated);
                    let _ = g.notify(&format!("Found {} custom tie texture(s)", st.custom_textures.len()));
                } else if row_id == Some("tex_clear") {
                    let p = self.current_preset_mut(&mut st);
                    p.custom_texture.clear();
                    if p.pattern == PatternKind::CustomTexture {
                        p.pattern = PatternKind::SolidSilk;
                    }
                    st.invalidate_all();
                    self.save_quiet(g, &st);
                    let updated = self.custom_tex_page(&st);
                    replace_page_rows(menu, updated);
                } else if row >= 2 {
                    if let Some(name) = st.custom_textures.get(row - 2).cloned() {
                        let p = self.current_preset_mut(&mut st);
                        p.custom_texture = name.clone();
                        p.pattern = PatternKind::CustomTexture;
                        p.mode = TieMode::Custom3D;
                        p.enabled = true;
                        st.invalidate_all();
                        self.save_quiet(g, &st);
                        let updated = self.custom_tex_page(&st);
                        replace_page_rows(menu, updated);
                        let _ = g.notify(&format!("Applied custom texture: {name}"));
                    }
                }
            }

            Event::Selected { page: PAGE_NATIVE, row } => {
                let mut st = self.state.borrow_mut();
                if row_id == Some("native_remove") {
                    let hash = self.current_preset(&st).native_item_hash;
                    if let Ok(me) = g.player() {
                        let _ = wardrobe::remove_native_item(g, &me, hash);
                    }
                    let p = self.current_preset_mut(&mut st);
                    p.native_item_hash = 0;
                    if p.mode == TieMode::NativeWardrobe {
                        p.enabled = false;
                    }
                    self.save_quiet(g, &st);
                    let updated = self.native_page(&st);
                    replace_page_rows(menu, updated);
                    let _ = g.notify("Removed native neckwear");
                } else if row >= 1 {
                    if let Some(item) = NATIVE_NECKWEAR.get(row - 1) {
                        let p = self.current_preset_mut(&mut st);
                        p.native_item_hash = item.hash;
                        p.native_variant_hash = 0;
                        p.mode = TieMode::NativeWardrobe;
                        p.enabled = true;
                        st.invalidate_all();
                        self.save_quiet(g, &st);
                        if let Ok(me) = g.player() {
                            let _ = wardrobe::equip_native_item(g, &me, item.hash, 0, item.display_label());
                        }
                        let updated = self.native_page(&st);
                        replace_page_rows(menu, updated);
                    }
                }
            }

            Event::Selected { page: PAGE_NPC, .. } => {
                let mut st = self.state.borrow_mut();
                match row_id {
                    Some("npc_equip") => {
                        // Copy the active protagonist's tie style onto NPC before equipping.
                        let active_p = st.config.preset(st.active_protagonist).clone();
                        st.config.npc = active_p;
                        match st.equip_nearest_npc(g) {
                            Ok(true) => {
                                self.save_quiet(g, &st);
                                let _ = g.notify("Equipped tie on nearest NPC!");
                            }
                            Ok(false) => {
                                let _ = g.notify("No NPC found within 15m");
                            }
                            Err(e) => {
                                let _ = g.notify(&format!("NPC equip failed: {e}"));
                            }
                        }
                    }
                    Some("npc_remove") => {
                        st.remove_npc_tie(g);
                        self.save_quiet(g, &st);
                        let _ = g.notify("Removed tie from nearest NPC");
                    }
                    Some("save_now") => {
                        match st.config.save_to_settings(g) {
                            Ok(()) => { let _ = g.notify("Saved Jason, Lucia & NPC tie presets"); }
                            Err(e) => { let _ = g.notify(&format!("Save failed: {e}")); }
                        }
                    }
                    _ => {}
                }
            }

            Event::Toggled { page: PAGE_NPC, on, .. } if row_id == Some("auto_reapply") => {
                let mut st = self.state.borrow_mut();
                st.config.auto_reapply = on;
                self.save_quiet(g, &st);
            }

            _ => {}
        }
        Ok(())
    }
}
