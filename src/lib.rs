//! # VIper Neckties & Bow Ties (`viper_neckties.dll`)
//!
//! Adds customizable 3D neckties, bow ties, bolo ties, loosened ties, ascots, and native GTA VI
//! wardrobe neckwear for Jason, Lucia, and nearby NPCs.
//!
//! Requested by **KLa902** in `#mod-requests`.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod config;
pub mod menu;
pub mod mesh;
pub mod renderer;
pub mod textures;
pub mod wardrobe;

use alloc::format;
use alloc::rc::Rc;
use core::cell::RefCell;

use viper::schedule::Flow;
use viper::{Key, Mod};

use crate::config::{TieMode, WidthPreset};
use crate::menu::NecktiesMenu;
use crate::renderer::TieRenderer;

#[cfg(not(test))]
viper::register!(register);

#[cfg_attr(test, allow(dead_code))]
fn register(m: &mut Mod) {
    let state = Rc::new(RefCell::new(TieRenderer::default()));

    // Standardized Mod Menu (auto-assigned F5-F12 in VIper Launcher Key Bindings + L3+R3 on pad).
    m.mod_menu(NecktiesMenu::new(state.clone()));

    // Quick Action: Wear Style / Cycle Tie Knot (KLa902 feedback). Unbound by default; rebindable
    // in VIper Launcher -> Key Bindings -> [keys] wear_style = "...".
    {
        let st = state.clone();
        m.action("wear_style", Key::None, move |g| {
            let mut r = st.borrow_mut();
            let who = TieRenderer::detect_protagonist(g);
            r.active_protagonist = who;
            let p = r.config.preset_mut(who);
            p.enabled = true;
            p.mode = TieMode::Custom3D;
            p.knot_style = p.knot_style.next();
            let knot_label = p.knot_style.label();
            let width = p.width_scale;
            r.invalidate_all();
            let _ = r.config.save_to_settings(g);
            g.notify(&format!("Wear Style -> Tie Knot: {knot_label} (Width {width:.2}x)"))
        });
    }

    // Quick Action: Cycle Tie Width Preset (Skinny -> Classic -> Wide).
    {
        let st = state.clone();
        m.action("cycle_width", Key::None, move |g| {
            let mut r = st.borrow_mut();
            let who = TieRenderer::detect_protagonist(g);
            r.active_protagonist = who;
            let p = r.config.preset_mut(who);
            p.enabled = true;
            p.mode = TieMode::Custom3D;
            let next_wp = WidthPreset::nearest(p.width_scale).next();
            p.width_scale = next_wp.scale();
            r.invalidate_all();
            let _ = r.config.save_to_settings(g);
            g.notify(&format!("Tie Width: {}", next_wp.label()))
        });
    }

    // Quick Action: Toggle Active Protagonist's Tie On/Off.
    {
        let st = state.clone();
        m.action("toggle_tie", Key::None, move |g| {
            let mut r = st.borrow_mut();
            let who = TieRenderer::detect_protagonist(g);
            r.active_protagonist = who;
            let p = r.config.preset_mut(who);
            p.enabled = !p.enabled;
            let on = p.enabled;
            let hash = p.native_item_hash;
            let is_native = p.mode == TieMode::NativeWardrobe;
            r.invalidate_all();
            let _ = r.config.save_to_settings(g);
            if !on && is_native {
                if let Ok(me) = g.player() {
                    let _ = wardrobe::remove_native_item(g, &me, hash);
                }
            }
            g.notify(&format!("{} tie {}", who.label(), if on { "equipped" } else { "removed" }))
        });
    }

    // Load saved presets and start per-frame skeleton-tracked tie renderer.
    {
        let st = state.clone();
        m.on_start(move |g| {
            {
                let mut r = st.borrow_mut();
                r.config.load_from_settings(g);
                r.active_protagonist = TieRenderer::detect_protagonist(g);
                r.refresh_custom_textures();
                r.invalidate_all();
            }
            let st_tick = st.clone();
            g.every(0, move |g| {
                st_tick.borrow_mut().tick(g);
                Ok(Flow::Continue)
            });
            viper::log!("neckties: v0.1.0 initialized");
            Ok(())
        });
    }

    // Clean up scene3d instances on hot reload / unload.
    {
        let st = state.clone();
        m.on_unload(move |_g| {
            st.borrow_mut().clear_scene();
            Ok(())
        });
    }
}
