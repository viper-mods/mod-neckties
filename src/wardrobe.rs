//! Native GTA VI 1.0.2.1 wardrobe neckwear browser & equiper (`viper::appearance::Outfit`).
//!
//! GTA VI 1.0.2.1's native wardrobe catalog ships neckwear such as Neck Gaiters, Silk
//! Headscarves, Chokers, Curb Chains, and Pendants (no standalone neckties — which is why our
//! Custom 3D Tie engine exists!). This module lets players browse, equip, and remove those
//! native GTA VI neckwear pieces directly onto Jason, Lucia, or nearby NPCs.

use alloc::format;
use alloc::string::String;

use viper::appearance::{Item, Outfit};
use viper::{Game, Ped, Result};

/// Gender compatibility tag for a native GTA VI wardrobe neckwear piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Jason,
    Lucia,
    Both,
}

impl Gender {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Jason => "Jason",
            Self::Lucia => "Lucia",
            Self::Both => "Unisex",
        }
    }
}

/// One native GTA VI 1.0.2.1 wardrobe neckwear entry.
#[derive(Clone, Copy, Debug)]
pub struct NativeNeckwear {
    pub hash: u32,
    pub name: &'static str,
    pub variant: &'static str,
    pub gender: Gender,
}

impl NativeNeckwear {
    pub fn display_label(&self) -> String {
        if self.variant.is_empty() {
            format!("{} [{}]", self.name, self.gender.label())
        } else {
            format!("{} — {} [{}]", self.name, self.variant, self.gender.label())
        }
    }
}

/// Curated GTA VI 1.0.2.1 native wardrobe neckwear pieces (verified 1.0.2.1 item hashes).
pub const NATIVE_NECKWEAR: &[NativeNeckwear] = &[
    // Neck Gaiters (Jason & Lucia)
    NativeNeckwear { hash: 0x7554_9C46, name: "Neck Gaiter", variant: "Black", gender: Gender::Jason },
    NativeNeckwear { hash: 0x196F_5A4F, name: "Neck Gaiter", variant: "Black", gender: Gender::Lucia },
    NativeNeckwear { hash: 0xAF70_107C, name: "Guardia Neck Gaiter", variant: "Red, White & Blue", gender: Gender::Jason },
    NativeNeckwear { hash: 0x7F47_B02C, name: "Neck Gaiter", variant: "Blue Digital Camo", gender: Gender::Jason },
    NativeNeckwear { hash: 0x222E_EBD6, name: "Neck Gaiter", variant: "Blue Digital Camo", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x6412_F9C3, name: "Neck Gaiter", variant: "Dark Olive", gender: Gender::Jason },
    NativeNeckwear { hash: 0xFFAC_26C9, name: "Neck Gaiter", variant: "Dark Olive", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x0EFB_4F91, name: "Neck Gaiter", variant: "Beige & Green Camo", gender: Gender::Jason },
    NativeNeckwear { hash: 0xF6B9_14EB, name: "Neck Gaiter", variant: "Beige & Green Camo", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x8CDE_CB5A, name: "Neck Gaiter", variant: "Leafy Camo", gender: Gender::Jason },
    NativeNeckwear { hash: 0xEDF0_8352, name: "Neck Gaiter", variant: "Leafy Camo", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x1C06_834B, name: "Reel Neck Gaiter", variant: "Gray Moss Scales", gender: Gender::Jason },
    NativeNeckwear { hash: 0x4180_3DEF, name: "Reel Neck Gaiter", variant: "Pale Blue Tie Dye", gender: Gender::Lucia },
    // Chains & Necklaces (Jason)
    NativeNeckwear { hash: 0x3874_B7F7, name: "Classic Curb Chain", variant: "Gold", gender: Gender::Jason },
    NativeNeckwear { hash: 0x5720_82D2, name: "Classic Curb Chain", variant: "Silver", gender: Gender::Jason },
    NativeNeckwear { hash: 0xF454_BFE1, name: "Classic Curb Chain", variant: "Dull Silver", gender: Gender::Jason },
    NativeNeckwear { hash: 0x0EB4_140C, name: "Chunky Curb Chain", variant: "Platinum", gender: Gender::Jason },
    // Chokers, Chains & Silk Scarves (Lucia)
    NativeNeckwear { hash: 0x2C07_2DCD, name: "Bead Choker", variant: "Monochrome", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x1950_8860, name: "Bead Choker", variant: "Classic", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x522C_BA69, name: "Beaded Choker", variant: "Pink & Teal", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x87C1_2591, name: "Beaded Choker", variant: "Walnut & Ivory", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x33B5_35E4, name: "Bejeweled Body Chains", variant: "Gold", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x83E2_D60A, name: "Bejeweled Body Chains", variant: "Rose Gold", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x2167_9149, name: "Bejeweled Body Chains", variant: "Silver", gender: Gender::Lucia },
    NativeNeckwear { hash: 0xC3A0_87DC, name: "Boxing Glove Pendant", variant: "Gold", gender: Gender::Lucia },
    NativeNeckwear { hash: 0xEDC7_B304, name: "Cowrie Shell Necklace", variant: "Beige & Brown", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x1553_821F, name: "Cowrie Shell Necklace", variant: "Brown & Gold", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x80C7_5958, name: "Silk Headscarf", variant: "Black & White Ornate", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x9305_FDD5, name: "Silk Headscarf", variant: "Leopard Print", gender: Gender::Lucia },
    NativeNeckwear { hash: 0x37C2_C754, name: "Silk Headscarf", variant: "White & Teal Tie Dye", gender: Gender::Lucia },
];

/// Equips a native GTA VI wardrobe item hash onto `ped` asynchronously via [`Outfit::apply`].
pub fn equip_native_item(g: &Game<'_>, ped: &Ped<'_>, hash: u32, variant: u32, label: String) -> Result<()> {
    let outfit = Outfit::of(g, ped)?;
    if let Err(e) = outfit.add(g, Item { hash, variant }) {
        outfit.release(g);
        return Err(e);
    }
    outfit.apply(g, ped, move |g, r| {
        outfit.release(g);
        match r {
            Ok(()) => {
                let _ = g.notify(&format!("Equipped native neckwear: {label}"));
            }
            Err(e) => {
                viper::log!("neckties: native equip failed ({hash:#010X}): {e}");
                let _ = g.notify(&format!("Couldn't equip {label}: {e}"));
            }
        }
        Ok(())
    })
}

/// Removes a native GTA VI wardrobe item hash from `ped` if currently worn.
pub fn remove_native_item(_g: &Game<'_>, ped: &Ped<'_>, hash: u32) -> Result<()> {
    if hash == 0 {
        return Ok(());
    }
    if ped.is_wearing(hash).unwrap_or(false) {
        ped.take_off(hash)?;
    }
    Ok(())
}

/// Finds a native catalog entry by hash.
pub fn find_by_hash(hash: u32) -> Option<&'static NativeNeckwear> {
    NATIVE_NECKWEAR.iter().find(|n| n.hash == hash)
}
