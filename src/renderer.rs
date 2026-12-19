//! Live `crSkeleton`-tracked 3D tie renderer (`viper::scene3d`) for Jason, Lucia, and Nearest NPC.
//!
//! Reads live `SKEL_Neck0`, `SKEL_Spine3`, and `SKEL_Spine2` object transforms from the ped's
//! `crSkeleton` (`SkeletonBufferView`) each frame, builds an orthonormal collar-and-chest frame,
//! and submits cached `.glb` tie instances to `viper::scene3d`.

use alloc::vec::Vec;

use viper::facial::SkeletonBufferView;
use viper::glb::bones::{SKEL_NECK0, SKEL_SPINE2, SKEL_SPINE3};
use viper::native_mesh::{ped_skeleton, plausible, skeleton_bone_index};
use viper::scene3d::{self, Instance, SceneCamera};
use viper::{Game, Ped, ScriptHandle, Vec3};

use crate::config::{NecktiesConfig, Protagonist, TieMode, TiePreset};
use crate::mesh::{build_tie_mesh, sqrt_f32};
use crate::textures::TieTexture;
use crate::wardrobe;

/// Model hashes for GTA VI's two protagonists (verified against VIper Trainer).
pub const JASON_MODEL_HASH: u64 = 0xFBF1_DAE4_1545_B75D;
pub const LUCIA_MODEL_HASH: u64 = 0x6B13_B6B4_3F95_9856;

/// High `scene3d` mesh slots (`0..64`) reserved for player and NPC ties to avoid colliding with
/// mods using low slots (`0..24`).
const SLOT_PLAYER: u32 = 48;
const SLOT_NPC: u32 = 49;

/// Cached GPU slot state so we only rebuild textures/meshes when a setting actually changes.
#[derive(Default)]
struct SlotCache {
    tex_fp: u64,
    tex: Option<TieTexture>,
    visual_fp: u64,
    registered: bool,
}

impl SlotCache {
    fn ensure_registered(&mut self, slot: u32, preset: &TiePreset) -> bool {
        let vfp = preset.visual_fingerprint();
        if self.registered && self.visual_fp == vfp {
            return true;
        }
        let tfp = preset.texture_fingerprint();
        if self.tex.is_none() || self.tex_fp != tfp {
            self.tex = Some(TieTexture::for_preset(preset));
            self.tex_fp = tfp;
        }
        let Some(ref tex) = self.tex else { return false };
        let mesh = build_tie_mesh(preset, tex);
        let glb = mesh.to_glb();
        match scene3d::register_glb(slot, &glb) {
            Ok(()) => {
                self.visual_fp = vfp;
                self.registered = true;
                true
            }
            Err(e) => {
                viper::log!("neckties: scene3d::register_glb(slot={slot}) failed: {e}");
                self.registered = false;
                false
            }
        }
    }

    fn invalidate(&mut self) {
        self.visual_fp = 0;
        self.registered = false;
    }
}

/// Live runtime state for the tie renderer.
pub struct TieRenderer {
    pub config: NecktiesConfig,
    pub active_protagonist: Protagonist,
    pub tracked_npc: Option<ScriptHandle>,
    pub custom_textures: Vec<alloc::string::String>,
    player_cache: SlotCache,
    npc_cache: SlotCache,
    last_submitted_nonempty: bool,
    last_native_applied: Option<(Protagonist, u32)>,
}

impl Default for TieRenderer {
    fn default() -> Self {
        Self {
            config: NecktiesConfig::default(),
            active_protagonist: Protagonist::Jason,
            tracked_npc: None,
            custom_textures: Vec::new(),
            player_cache: SlotCache::default(),
            npc_cache: SlotCache::default(),
            last_submitted_nonempty: false,
            last_native_applied: None,
        }
    }
}

impl TieRenderer {
    /// Detects which protagonist the player currently controls (defaults to Jason for custom peds).
    pub fn detect_protagonist(g: &Game<'_>) -> Protagonist {
        if let Ok(me) = g.player() {
            if let Ok(model) = me.entity().model() {
                if model.hash() == LUCIA_MODEL_HASH {
                    return Protagonist::Lucia;
                }
            }
        }
        Protagonist::Jason
    }

    /// Forces mesh rebuild on next tick (e.g. after config reload or texture refresh).
    pub fn invalidate_all(&mut self) {
        self.player_cache.invalidate();
        self.npc_cache.invalidate();
    }

    /// Refreshes the list of custom PNG/JPG/BMP/TGA textures in `mods/ties/`.
    pub fn refresh_custom_textures(&mut self) {
        self.custom_textures = crate::textures::discover_custom_textures();
    }

    /// Finds the nearest non-player live ped within `15.0 m` and binds it as the NPC tie target.
    pub fn equip_nearest_npc(&mut self, g: &Game<'_>) -> viper::Result<bool> {
        let me = g.player()?;
        let my_handle = me.entity().handle()?;
        let my_pos = me.entity().position()?;
        let peds = g.peds_near(my_pos, 15.0);
        for ped in peds {
            if let Ok(h) = ped.entity().handle() {
                if h != my_handle {
                    self.tracked_npc = Some(h);
                    self.config.npc.enabled = true;
                    self.npc_cache.invalidate();
                    if self.config.npc.mode == TieMode::NativeWardrobe && self.config.npc.native_item_hash != 0 {
                        let label = wardrobe::find_by_hash(self.config.npc.native_item_hash)
                            .map(|w| w.display_label())
                            .unwrap_or_else(|| alloc::format!("{:#010X}", self.config.npc.native_item_hash));
                        let _ = wardrobe::equip_native_item(
                            g,
                            &ped,
                            self.config.npc.native_item_hash,
                            self.config.npc.native_variant_hash,
                            label,
                        );
                    }
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Removes any equipped tie from the tracked NPC.
    pub fn remove_npc_tie(&mut self, g: &Game<'_>) {
        if let Some(h) = self.tracked_npc.take() {
            if let Ok(me) = g.player() {
                if let Ok(pos) = me.entity().position() {
                    for ped in g.peds_near(pos, 40.0) {
                        if ped.entity().handle().ok() == Some(h) {
                            let _ = wardrobe::remove_native_item(g, &ped, self.config.npc.native_item_hash);
                            break;
                        }
                    }
                }
            }
        }
        self.config.npc.enabled = false;
        self.npc_cache.invalidate();
    }

    /// Cleanly clears all `scene3d` tie instances (called on mod unload or when all ties disabled).
    pub fn clear_scene(&mut self) {
        if self.last_submitted_nonempty {
            scene3d::clear();
            self.last_submitted_nonempty = false;
        }
    }

    /// Per-frame update: tracks protagonist switches, builds cached `.glb` meshes if dirty,
    /// reads live `crSkeleton` collar transforms, and submits instances to `viper::scene3d`.
    pub fn tick(&mut self, g: &Game<'_>) {
        let Ok(me) = g.player() else {
            self.clear_scene();
            return;
        };

        let who = Self::detect_protagonist(g);
        if who != self.active_protagonist {
            self.active_protagonist = who;
            if self.config.auto_reapply {
                self.player_cache.invalidate();
                self.last_native_applied = None;
            }
        }

        // Auto-apply native wardrobe neckwear if the active protagonist is in NativeWardrobe mode.
        let p_preset = self.config.preset(self.active_protagonist).clone();
        if p_preset.enabled && p_preset.mode == TieMode::NativeWardrobe && p_preset.native_item_hash != 0 {
            let key = (self.active_protagonist, p_preset.native_item_hash);
            if self.last_native_applied != Some(key) {
                self.last_native_applied = Some(key);
                let label = wardrobe::find_by_hash(p_preset.native_item_hash)
                    .map(|w| w.display_label())
                    .unwrap_or_else(|| alloc::format!("{:#010X}", p_preset.native_item_hash));
                let _ = wardrobe::equip_native_item(
                    g,
                    &me,
                    p_preset.native_item_hash,
                    p_preset.native_variant_hash,
                    label,
                );
            }
        }

        if !scene3d::is_available() {
            return;
        }

        let mut instances: Vec<Instance> = Vec::with_capacity(2);

        // 1. Player custom 3D tie.
        if p_preset.enabled && p_preset.mode == TieMode::Custom3D {
            if self.player_cache.ensure_registered(SLOT_PLAYER, &p_preset) {
                if let Some((pos, right, fwd, up)) = collar_world_frame(&me) {
                    instances.push(Instance::new(SLOT_PLAYER, pos, 1.0).with_basis(right, fwd, up));
                }
            }
        }

        // 2. Nearest NPC custom 3D tie.
        if self.config.npc.enabled && self.config.npc.mode == TieMode::Custom3D {
            if let Some(npc_h) = self.tracked_npc {
                if let Ok(my_pos) = me.entity().position() {
                    let mut found_npc = false;
                    for ped in g.peds_near(my_pos, 35.0) {
                        if ped.entity().handle().ok() == Some(npc_h) {
                            found_npc = true;
                            if self.npc_cache.ensure_registered(SLOT_NPC, &self.config.npc) {
                                if let Some((pos, right, fwd, up)) = collar_world_frame(&ped) {
                                    instances.push(Instance::new(SLOT_NPC, pos, 1.0).with_basis(right, fwd, up));
                                }
                            }
                            break;
                        }
                    }
                    if !found_npc {
                        // NPC despawned or walked far away; keep preset enabled=false until re-equipped.
                        self.tracked_npc = None;
                        self.config.npc.enabled = false;
                    }
                }
            }
        }

        if !instances.is_empty() {
            let cam = SceneCamera::from_game(g);
            scene3d::submit(&cam, &instances);
            self.last_submitted_nonempty = true;
        } else if self.last_submitted_nonempty {
            scene3d::clear();
            self.last_submitted_nonempty = false;
        }
    }
}

/// Computes the live world-space collar anchor `(pos, right, forward, up)` for `ped` by reading
/// `SKEL_Neck0`, `SKEL_Spine3`, and `SKEL_Spine2` directly from `crSkeleton` (`SkeletonBufferView`).
/// Falls back cleanly to the entity's position & basis if the skeleton is temporarily unavailable.
fn collar_world_frame(ped: &Ped<'_>) -> Option<(Vec3, Vec3, Vec3, Vec3)> {
    let epos = ped.entity().position().ok()?;
    let [er, ef, eu] = ped.entity().basis().ok()?;
    let to_world = |v: [f32; 3]| epos + er * v[0] + ef * v[1] + eu * v[2];
    let dir_world = |v: [f32; 3]| er * v[0] + ef * v[1] + eu * v[2];

    let skel = ped_skeleton(ped);
    if plausible(skel) {
        if let Some(view) = unsafe { SkeletonBufferView::from_skeleton(skel) } {
            let read_bone = |bone_id: u32| -> Option<[f32; 3]> {
                let bi = skeleton_bone_index(skel, bone_id)? as usize;
                let slot = view.bone_to_slot(bi)?;
                let obj = view.read_object(slot)?;
                let t = [obj.trans[0], obj.trans[1], obj.trans[2]];
                if t[0].is_finite() && t[1].is_finite() && t[2].is_finite() {
                    Some(t)
                } else {
                    None
                }
            };

            if let (Some(neck), Some(spine3)) = (read_bone(SKEL_NECK0), read_bone(SKEL_SPINE3)) {
                let spine2 = read_bone(SKEL_SPINE2).unwrap_or(spine3);

                // Collar throat junction sits slightly above Spine3 toward Neck0, projected forward
                // onto the anterior shirt-collar plane (+0.075 m along torso forward).
                let neck_w = to_world(neck);
                let s3_w = to_world(spine3);
                let s2_w = to_world(spine2);

                // Up axis follows the live spine3 -> neck0 vector (or spine2 -> neck0).
                let up_raw = neck_w - s2_w;
                let up = normalize_vec3(up_raw).unwrap_or(eu);

                // Project entity forward orthogonal to live spine up so chest pitch tilts the tie
                // naturally with the ped's posture (walking, sprinting, crouching, seated in cars!).
                let ef_proj = ef - up * dot_vec3(ef, up);
                let fwd = normalize_vec3(ef_proj).unwrap_or_else(|| normalize_vec3(dir_world([0.0, 1.0, 0.0])).unwrap_or(ef));
                let right = normalize_vec3(cross_vec3(fwd, up)).unwrap_or(er);
                let fwd_ortho = normalize_vec3(cross_vec3(up, right)).unwrap_or(fwd);

                let collar_base = s3_w * 0.42 + neck_w * 0.58;
                let pos = collar_base + fwd_ortho * 0.078 - up * 0.015;
                return Some((pos, right, fwd_ortho, up));
            }
        }
    }

    // Graceful anatomical fallback when skeleton is momentarily unloaded.
    let pos = epos + eu * 0.48 + ef * 0.11;
    Some((pos, er, ef, eu))
}

#[inline]
fn dot_vec3(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

#[inline]
fn cross_vec3(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

#[inline]
fn normalize_vec3(v: Vec3) -> Option<Vec3> {
    let l2 = dot_vec3(v, v);
    if l2 > 1e-8 && l2.is_finite() {
        let inv = 1.0 / sqrt_f32(l2);
        Some(Vec3::new(v.x * inv, v.y * inv, v.z * inv))
    } else {
        None
    }
}
