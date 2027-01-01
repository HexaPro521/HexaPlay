//! Colours of boards and cards. Everything else comes from `hexa_ui::Palette`.

use eframe::egui::Color32;

const fn hex(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

pub const SQUARE_LIGHT: Color32 = hex(0xD9D3E3);
pub const SQUARE_DARK: Color32 = hex(0x83759B);
pub const SQUARE_LAST: Color32 = Color32::from_rgba_premultiplied(0x60, 0x50, 0x08, 0x70);
pub const SQUARE_PICK: Color32 = Color32::from_rgba_premultiplied(0x18, 0x60, 0x68, 0x80);
pub const SQUARE_CHECK: Color32 = Color32::from_rgba_premultiplied(0x98, 0x18, 0x18, 0xA0);
pub const HINT: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 0x48);
pub const PIECE_LIGHT: Color32 = hex(0xFAFAFA);
pub const PIECE_DARK: Color32 = hex(0x2B2830);

/// The numbers one to eight between the mines.
pub fn count(n: usize, dark: bool) -> Color32 {
    const DARK: [u32; 8] = [0x7DB7FF, 0x7EDC8A, 0xFF8A80, 0xC9A6FF, 0xFFB86B, 0x67E8F9, 0xE4E4E7, 0xA1A1AA];
    const LIGHT: [u32; 8] = [0x1D5FBF, 0x1E7B34, 0xC62828, 0x6B2FB3, 0xA35200, 0x0E7490, 0x1F1F23, 0x5F5F68];
    hex((if dark { DARK } else { LIGHT })[(n - 1).min(7)])
}
/// One colour for each player.
pub const SEATS: [Color32; MOST] = seats();
/// Players and robots in one game, at the most.
pub const MOST: usize = 32;
/// Six colours, then lighter and darker ones of the same.
const fn seats() -> [Color32; MOST] {
    const BASE: [u32; 6] = [0x4CC9F0, 0xF15BB5, 0xF9C74F, 0x80D36B, 0xF8814B, 0x9B8CFF];
    // Per cent towards white, or towards black.
    const SHADE: [i32; 6] = [0, -38, 50, -60, 74, -20];
    let mut all = [Color32::BLACK; MOST];
    let mut i = 0;
    while i < MOST {
        let (c, k) = (BASE[i % 6], SHADE[i / 6]);
        let to = if k > 0 { 255 } else { 0 };
        let mut n = 0;
        let mut at = 0;
        while at < 24 {
            let x = ((c >> at) & 255) as i32;
            n |= ((x + (to - x) * k.abs() / 100) as u32) << at;
            at += 8;
        }
        all[i] = hex(n);
        i += 1;
    }
    all
}
/// Rows that came from another player.
pub const SENT: Color32 = hex(0x8A8A94);
/// The seven falling blocks.
pub const BLOCKS: [Color32; 7] = [hex(0x67E8F9), hex(0xF5C451), hex(0xC06BF0), hex(0x7EDC8A), hex(0xF47B8F), hex(0x7AA5EE), hex(0xF5A05B)];

// The 3D games ---------------------------------------------------------------------------

/// Top and bottom of the sky, then two colours of the floor and that of its side.
pub const WORLDS: [[Color32; 5]; 8] = [
    [hex(0x3F8FD8), hex(0xBFE3F5), hex(0x6CC36B), hex(0x5DB45E), hex(0x8A6242)], // meadow
    [hex(0x5C9BD6), hex(0xE4F2FA), hex(0xE6F1F8), hex(0xCFE2EE), hex(0x86B4D3)], // ice
    [hex(0x2A1033), hex(0xD9552B), hex(0x7B6F78), hex(0x6A5F69), hex(0x3B333B)], // lava
    [hex(0x070A1C), hex(0x2B2A66), hex(0x5A5FA8), hex(0x4C5096), hex(0x2F3168)], // space
    [hex(0x2C9AC9), hex(0xC9F0F3), hex(0xF0D9A0), hex(0xE5CB8C), hex(0xB99658)], // beach
    [hex(0x7A3E9D), hex(0xF7B7D2), hex(0xF4C6DF), hex(0xE9AFD0), hex(0xB4649A)], // sweets
    [hex(0x1B2434), hex(0x59708C), hex(0x7F8FA3), hex(0x718196), hex(0x46536A)], // town
    [hex(0x14305E), hex(0x6CB6D9), hex(0xC89B66), hex(0xBB8D59), hex(0x7C5733)], // wood
];
pub const LAVA: Color32 = hex(0xF4691E);
pub const WATER: Color32 = hex(0x2E86C8);
pub const GOLD: Color32 = hex(0xFFD23F);
pub const RED: Color32 = hex(0xE5383B);
pub const GREEN: Color32 = hex(0x38B65A);
pub const BLUE: Color32 = hex(0x3A78E0);
pub const VIOLET: Color32 = hex(0x9156D9);
pub const ORANGE: Color32 = hex(0xF58A2C);
pub const WHITE: Color32 = hex(0xF6F6F8);
pub const COAL: Color32 = hex(0x2A2A31);
pub const STONE: Color32 = hex(0x8C8C98);
pub const WOOD: Color32 = hex(0xA8713F);
pub const ROAD: Color32 = hex(0x4A4A54);
/// The two boosts of the drift race.
pub const RACE_SMALL: Color32 = hex(0x6CC4F2);
pub const RACE_LARGE: Color32 = hex(0xF29A2E);
/// On a map: gates that give a boost, and pads that throw a car up.
pub const RACE_GATE: Color32 = hex(0xE86FC0);
pub const RACE_JUMP: Color32 = hex(0x6FD66B);
/// On a map, where the road is low.
pub const RACE_LOW: Color32 = hex(0x2F5FC4);
pub const PINK: Color32 = hex(0xF48FB8);
/// Colours that are called by name.
pub const CALLED: [(Color32, &str); 5] = [(RED, "RED"), (BLUE, "BLUE"), (GOLD, "YELLOW"), (GREEN, "GREEN"), (VIOLET, "VIOLET")];
