pub mod color;
pub mod default;
pub mod font;
pub mod icon_theme;
pub mod modern;
pub mod tokens;

const BASE_FONT_SIZE: f32 = 14.0;
const MIN_SCALED_SIZE: f32 = 8.0;

pub(crate) fn scale_size(design_size: f32, user_font_size: f32) -> f32 {
    (design_size * user_font_size / BASE_FONT_SIZE)
        .round()
        .max(MIN_SCALED_SIZE)
}

pub use color::{AppTheme, ColorPalette, DARK_PALETTE, LIGHT_PALETTE};
pub use default::{
    badge_style, default_button, default_button_danger, default_button_primary,
    default_button_secondary, default_card, default_checkbox, default_dialog, default_grid_card,
    default_inset, default_menu, default_pick_list, default_raised, default_root,
    default_row_button, default_rule, default_scrollable, default_slider, default_text_input,
    default_toggler, default_tooltip, video_controls_pill, video_pill_button, video_slider,
};
