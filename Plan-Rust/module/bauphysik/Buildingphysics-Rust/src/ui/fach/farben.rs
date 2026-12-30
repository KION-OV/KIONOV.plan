pub const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub const INK: Color32 = rgb(17, 32, 51);
pub const NAV: Color32 = rgb(16, 27, 44);
pub const SEL: Color32 = rgb(34, 56, 80);
pub const PET: Color32 = rgb(0, 120, 140);
pub const ICE: Color32 = rgb(67, 213, 230);
pub const CYAN: Color32 = rgb(0, 178, 204);
pub const DIM: Color32 = rgb(82, 98, 120);
pub const LINE: Color32 = rgb(215, 223, 232);
pub const PALE: Color32 = rgb(235, 241, 245);
pub const PAPER: Color32 = rgb(247, 248, 250);
pub const MINT: Color32 = rgb(231, 244, 246);
pub const WHITE: Color32 = Color32::WHITE;
pub const WARN: Color32 = rgb(145, 71, 7);
pub const WARM: Color32 = rgb(203, 109, 33);
pub const GREEN: Color32 = rgb(8, 121, 83);
pub const RED: Color32 = rgb(180, 35, 24);
pub fn boxat(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn font(s: f32) -> FontId {
    FontId::proportional(s)
}
pub fn bold(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("Semi".into()))
}
