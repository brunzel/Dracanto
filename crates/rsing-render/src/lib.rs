//! Own wgpu 2D renderer: text (shaping + glyph atlas), rounded rects,
//! arcs, vertical fades. Design-system colors and embedded OFL fonts.

pub mod backdrop;
pub mod draw;
pub mod icons;
pub mod image;
pub mod pad_signs;
pub mod renderer;
pub mod text;
pub mod theme;

pub use draw::{Color, DrawList, Instance, KIND_LINE};
pub use icons::{draw_icon, Rect};
pub use image::{
    decode_image_rgba8, load_image_rgba8, save_rgba8_png, to_square, ImageData, ImageDraw,
    ImageRenderer, ImageTexture,
};
pub use pad_signs::{PadSign, PadStyle};
pub use renderer::Renderer;
pub use renderer::{create_gpu, offscreen_target, readback_rgba8, Gpu, Target};
pub use text::{FontSpec, TextRenderer};
pub use theme::{
    active_palette, palette_for, set_active_palette, FontFamily, Scenery, ThemeCatalog,
    ThemePalette, Weight, ACCENT, ACCENT2, ACCENT_HOT, BG, BORDER, BUILTIN_THEME_NAMES, CANTI_GLOW,
    DANGER, GOLD, INFO, LYRICS_NEXT, MIDNIGHT_PALETTE, ON_SCRIM, PANEL, PANEL_BORDER, PANEL_SOFT,
    PLAYER_COLORS, RETRO_BLUE_PALETTE, SAGE_PALETTE, SCRIM, SUCCESS, SURFACE, SURFACE_SOFT, TEXT,
    TEXT_DIM, TEXT_MUTED, TEXT_SECONDARY, WARM_SAND_PALETTE,
};

pub mod scene3d;
