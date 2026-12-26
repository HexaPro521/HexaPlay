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
pub const SEATS: [Color32; 6] = [hex(0x4CC9F0), hex(0xF15BB5), hex(0xF9C74F), hex(0x80D36B), hex(0xF8814B), hex(0x9B8CFF)];
/// Rows that came from another player.
pub const SENT: Color32 = hex(0x8A8A94);
/// The seven falling blocks.
pub const BLOCKS: [Color32; 7] = [hex(0x67E8F9), hex(0xF5C451), hex(0xC06BF0), hex(0x7EDC8A), hex(0xF47B8F), hex(0x7AA5EE), hex(0xF5A05B)];
