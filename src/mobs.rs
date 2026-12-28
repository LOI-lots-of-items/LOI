//! How large mobs look. The game centres a mob in a picture by its hitbox, but many models reach
//! past it: a horse's head, a squid's tentacles, a phantom's wings. Without this, the picture cuts
//! them off.

/// What a mob takes in a picture, in blocks from its feet, its body turned a little.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub width: f32,
    pub bottom: f32,
    pub top: f32,
}

/// The mobs whose model reaches well past their hitbox: width, bottom, top. Measured on the
/// models of Minecraft 26.4.1.
const LARGER: &[(&str, [f32; 3])] = &[
    ("blaze", [1.4, 0.1, 1.9]),
    ("bogged", [0.9, 0.0, 2.25]),
    ("camel", [2.2, -0.1, 2.9]),
    ("camel_husk", [2.2, -0.1, 2.9]),
    ("cave_spider", [1.55, -0.1, 0.75]),
    ("chicken", [0.65, 0.0, 1.05]),
    ("copper_golem", [0.95, 0.0, 1.55]),
    ("cow", [1.15, -0.1, 1.7]),
    ("dolphin", [1.45, -0.15, 0.85]),
    ("donkey", [1.25, -0.1, 2.15]),
    ("elder_guardian", [4.3, -0.8, 3.15]),
    ("ghast", [5.7, -4.0, 4.5]),
    ("glow_squid", [1.0, -1.35, 0.9]),
    ("guardian", [1.85, -0.35, 1.35]),
    ("hoglin", [2.1, -0.15, 2.1]),
    ("horse", [1.4, -0.15, 2.5]),
    ("husk", [1.15, 0.0, 2.25]),
    ("llama", [1.25, -0.1, 2.35]),
    ("mooshroom", [1.15, -0.1, 1.7]),
    ("mule", [1.25, -0.1, 2.3]),
    ("nautilus", [1.35, -0.2, 1.25]),
    ("panda", [1.8, -0.15, 1.5]),
    ("phantom", [2.9, -0.4, 0.8]),
    ("pig", [1.1, -0.1, 1.15]),
    ("polar_bear", [1.65, -0.15, 1.6]),
    ("rabbit", [0.8, 0.0, 1.1]),
    ("ravager", [2.6, -0.25, 2.7]),
    ("skeleton_horse", [1.25, -0.1, 2.3]),
    ("snow_golem", [1.3, 0.0, 1.9]),
    ("spider", [2.2, -0.15, 1.05]),
    ("squid", [1.0, -1.35, 0.9]),
    ("strider", [1.9, 0.0, 1.95]),
    ("trader_llama", [1.25, -0.1, 2.35]),
    ("turtle", [2.2, -0.15, 0.75]),
    ("warden", [2.3, 0.0, 3.75]),
    ("witch", [1.1, 0.0, 2.6]),
    ("wither", [3.2, 0.2, 3.7]),
    ("zoglin", [2.1, -0.15, 2.1]),
    ("zombie_horse", [1.25, -0.1, 2.3]),
    ("zombie_nautilus", [1.35, -0.2, 1.25]),
    ("zombie_villager", [1.15, 0.0, 2.25]),
];

/// What `kind` takes in a picture; for the others, its hitbox (`[width, height]`) and some room
/// around it, for the arms of one that stands and the length of one that walks on four legs.
pub fn seen(kind: &str, [width, height]: [f32; 2]) -> Seen {
    let larger = kind.strip_prefix("minecraft:").and_then(|name| LARGER.iter().find(|(known, _)| *known == name));
    match larger {
        Some(&(_, [width, bottom, top])) => Seen { width, bottom, top },
        None => Seen { width: (width * 1.25).max(height * 0.55), bottom: height * -0.04, top: height * 1.08 },
    }
}

impl Seen {
    /// The size (pixels per block, at most `largest`) that fits a picture of `room` pixels, and how
    /// many blocks lower than its hitbox's middle the mob goes to be in the middle of it.
    pub fn fit(self, height: f32, room: [f32; 2], largest: f32) -> (f32, f32) {
        let tall = (self.top - self.bottom).max(0.1);
        let size = (room[0] / self.width.max(0.1)).min(room[1] / tall).min(largest);
        (size, (self.top + self.bottom) / 2.0 - height / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_horse_keeps_its_head() {
        let horse = seen("minecraft:horse", [1.4, 1.6]);
        let (size, down) = horse.fit(1.6, [40.0, 54.0], 30.0);
        // From the middle of the picture: its feet are `height / 2 + down` blocks lower.
        let y = |blocks: f32| (1.6 / 2.0 + down - blocks) * size;
        assert!(y(horse.top) >= -27.01 && y(horse.bottom) <= 27.01, "{} {}", y(horse.top), y(horse.bottom));
        assert!(horse.width * size <= 40.01);
    }

    #[test]
    fn a_mob_of_a_mod_gets_its_hitbox_and_some_room() {
        assert_eq!(seen("mymod:horse", [1.0, 1.0]), Seen { width: 1.25, bottom: -0.04, top: 1.08 });
        // A small one is not magnified past the player's size in the inventory.
        assert_eq!(seen("minecraft:slime", [0.5, 0.5]).fit(0.5, [40.0, 54.0], 30.0).0, 30.0);
    }

    #[test]
    fn the_table_is_sorted_and_sensible() {
        assert!(LARGER.is_sorted_by_key(|(name, _)| *name));
        assert!(LARGER.iter().all(|(_, [width, bottom, top])| *width > 0.0 && bottom < top));
    }
}
