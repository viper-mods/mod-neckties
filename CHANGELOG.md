# Changelog

## v0.1.0

- Initial release fulfilling community mod request **#💡│mod-requests -> "Ties"** by **KLa902**.
- **8 sculpted 3D procedural tie types**: Classic Four-in-Hand, Skinny / Slim Tie, Wide Power Tie, Classic Bow Tie, Butterfly Bow Tie, Vice / Leonida Bolo Tie (with medallion clasp & metallic aglets), Loosened / After-Hours Tie, and Ascot / Cravat.
- **Native GTA VI Wardrobe Ties browser**: discovers and equips native GTA VI `neckwear` / tie / cravat pieces and all of their variants directly onto Jason, Lucia, or NPCs.
- **Dual-engine rendering**: Native RAGE9 skinned clothing drawable swap (full PBR lighting, shadows, depth occlusion, and `SKEL_Neck0`/`SKEL_Spine3`/`SKEL_Spine2` skinning across VIctory, Vodka, and LARP) with automatic `crSkeleton`-tracked `scene3d` PBR `.glb` fallback for bare-collar / incompatible outfits.
- **Live geometry tuning**: Width (`0.55x–1.60x`), Length (`0.70x–1.30x`), Knot Scale (`0.70x–1.45x`), and fine collar fit offsets (`Forward/Back`, `Up/Down`, `Collar Tilt`).
- **Colors, patterns & PBR finishes**: 16 curated colors + custom primary & secondary accent RGB sliders, 9 procedural PBR patterns (Solid Silk, Regimental Stripes, Fine Pinstripes, Polka Dots, Tartan/Plaid, Checkered/Gingham, Vice Sunset Gradient, Herringbone, Paisley), 4 fabric finishes (Silk Sheen, Matte Wool, Satin Gloss, Textured Knit), and custom PNG/JPG/BMP/TGA texture loading from `mods/ties/`.
- **Protagonist persistence & NPC bonus**: Separate auto-reapplied presets for Jason and Lucia, Nearest NPC tie equipping, clean vanilla restore on toggle-off/unload, in-game VIper Menu (`menu` action, auto-assigned key + controller support), and custom VIper Launcher HTML UI (`viper_neckties.ui.html`).
