use iced::widget::{button, container, pick_list, scrollable, text_editor, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};
use jirush_core::config::ThemePreference;
use jirush_core::models::StatusCategory;

/// Atlassian Design System (ADS) inspired color palette for Light & Dark modes.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg_canvas: Color,
    pub bg_sunken: Color,
    pub bg_card: Color,
    pub bg_card_hover: Color,
    pub bg_nav_selected: Color,
    pub bg_input: Color,
    pub bg_code: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_subtle: Color,
    pub text_subtlest: Color,
    pub brand: Color,
    pub brand_hover: Color,
    pub brand_text: Color,
    pub status_todo_bg: Color,
    pub status_todo_fg: Color,
    pub status_prog_bg: Color,
    pub status_prog_fg: Color,
    pub status_done_bg: Color,
    pub status_done_fg: Color,
    pub danger_bg: Color,
    pub danger_fg: Color,
    pub warn_bg: Color,
    pub warn_fg: Color,
    pub info_bg: Color,
    pub info_fg: Color,
    pub success_bg: Color,
    pub success_fg: Color,
    pub shadow_color: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub const LIGHT_PALETTE: Palette = Palette {
    is_dark: false,
    bg_canvas: rgb(0xFF, 0xFF, 0xFF),
    bg_sunken: rgb(0xF7, 0xF8, 0xF9),
    bg_card: rgb(0xFF, 0xFF, 0xFF),
    bg_card_hover: rgb(0xF1, 0xF2, 0xF4),
    bg_nav_selected: rgb(0xE9, 0xF2, 0xFF),
    bg_input: rgb(0xFF, 0xFF, 0xFF),
    bg_code: rgb(0xF1, 0xF2, 0xF4),
    border_subtle: rgb(0xDC, 0xDF, 0xE4),
    border_strong: rgb(0xB3, 0xB9, 0xC4),
    text_primary: rgb(0x17, 0x2B, 0x4D),
    text_subtle: rgb(0x44, 0x54, 0x6F),
    text_subtlest: rgb(0x62, 0x6F, 0x86),
    brand: rgb(0x0C, 0x66, 0xE4),
    brand_hover: rgb(0x00, 0x55, 0xCC),
    brand_text: rgb(0xFF, 0xFF, 0xFF),
    status_todo_bg: rgb(0xDF, 0xE1, 0xE6),
    status_todo_fg: rgb(0x44, 0x54, 0x6F),
    status_prog_bg: rgb(0xE9, 0xF2, 0xFF),
    status_prog_fg: rgb(0x00, 0x55, 0xCC),
    status_done_bg: rgb(0xDC, 0xFF, 0xF1),
    status_done_fg: rgb(0x21, 0x6E, 0x4E),
    danger_bg: rgb(0xFF, 0xEC, 0xEB),
    danger_fg: rgb(0xAE, 0x2E, 0x24),
    warn_bg: rgb(0xFF, 0xF7, 0xD6),
    warn_fg: rgb(0x97, 0x4F, 0x0C),
    info_bg: rgb(0xE9, 0xF2, 0xFF),
    info_fg: rgb(0x00, 0x55, 0xCC),
    success_bg: rgb(0xDC, 0xFF, 0xF1),
    success_fg: rgb(0x21, 0x6E, 0x4E),
    shadow_color: rgba(0x09, 0x1E, 0x42, 0.08),
};

pub const DARK_PALETTE: Palette = Palette {
    is_dark: true,
    bg_canvas: rgb(0x1D, 0x21, 0x25),
    bg_sunken: rgb(0x16, 0x1A, 0x1D),
    bg_card: rgb(0x22, 0x27, 0x2B),
    bg_card_hover: rgb(0x28, 0x2E, 0x33),
    bg_nav_selected: rgb(0x1C, 0x2B, 0x41),
    bg_input: rgb(0x22, 0x27, 0x2B),
    bg_code: rgb(0x2C, 0x33, 0x3A),
    border_subtle: rgb(0x2C, 0x33, 0x3A),
    border_strong: rgb(0x45, 0x4F, 0x59),
    text_primary: rgb(0xB6, 0xC2, 0xCF),
    text_subtle: rgb(0x9F, 0xAD, 0xBC),
    text_subtlest: rgb(0x8C, 0x9B, 0xAB),
    brand: rgb(0x57, 0x9D, 0xFF),
    brand_hover: rgb(0x85, 0xB8, 0xFF),
    brand_text: rgb(0x1D, 0x21, 0x25),
    status_todo_bg: rgb(0x2C, 0x33, 0x3A),
    status_todo_fg: rgb(0x9F, 0xAD, 0xBC),
    status_prog_bg: rgb(0x1C, 0x2B, 0x41),
    status_prog_fg: rgb(0x85, 0xB8, 0xFF),
    status_done_bg: rgb(0x1C, 0x33, 0x29),
    status_done_fg: rgb(0x7E, 0xE2, 0xB8),
    danger_bg: rgb(0x42, 0x22, 0x1F),
    danger_fg: rgb(0xFD, 0x98, 0x91),
    warn_bg: rgb(0x33, 0x2E, 0x1B),
    warn_fg: rgb(0xF5, 0xCD, 0x47),
    info_bg: rgb(0x1C, 0x2B, 0x41),
    info_fg: rgb(0x85, 0xB8, 0xFF),
    success_bg: rgb(0x1C, 0x33, 0x29),
    success_fg: rgb(0x7E, 0xE2, 0xB8),
    shadow_color: rgba(0x00, 0x00, 0x00, 0.35),
};

pub fn palette(pref: ThemePreference) -> Palette {
    match pref {
        ThemePreference::Light => LIGHT_PALETTE,
        ThemePreference::Dark => DARK_PALETTE,
    }
}

pub fn iced_theme(pref: ThemePreference) -> Theme {
    match pref {
        ThemePreference::Light => Theme::Light,
        ThemePreference::Dark => Theme::Dark,
    }
}

pub fn status_colors(p: Palette, cat: StatusCategory) -> (Color, Color) {
    match cat {
        StatusCategory::ToDo | StatusCategory::Unknown => (p.status_todo_bg, p.status_todo_fg),
        StatusCategory::InProgress => (p.status_prog_bg, p.status_prog_fg),
        StatusCategory::Done => (p.status_done_bg, p.status_done_fg),
    }
}

pub fn avatar_color(seed: &str) -> Color {
    const COLORS: &[Color] = &[
        rgb(0x0C, 0x66, 0xE4),
        rgb(0x65, 0x54, 0xC0),
        rgb(0x00, 0x87, 0x5A),
        rgb(0xD9, 0x77, 0x06),
        rgb(0xDE, 0x35, 0x0B),
        rgb(0x00, 0xA3, 0xBF),
    ];
    let hash = seed
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_add(b as usize));
    COLORS[hash % COLORS.len()]
}

// --- Reusable Container Styles ---

pub fn surface_canvas(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_canvas)),
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn surface_sunken(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_sunken)),
        text_color: Some(p.text_primary),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn topbar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_canvas)),
        text_color: Some(p.text_primary),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn elevated_card(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_card)),
        text_color: Some(p.text_primary),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow {
            color: p.shadow_color,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        ..Default::default()
    }
}

pub fn board_column_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_sunken)),
        text_color: Some(p.text_primary),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn bordered_panel(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_card)),
        text_color: Some(p.text_primary),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn pill_container(bg: Color, fg: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(fg),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn modal_backdrop(_p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(rgba(0x09, 0x1E, 0x42, 0.54))),
        ..Default::default()
    }
}

// --- Reusable Button Styles ---

pub fn btn_primary(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.brand_hover,
            _ => p.brand,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.brand_text,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn btn_subtle(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => {
                Some(Background::Color(p.bg_card_hover))
            }
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: p.text_subtle,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn btn_secondary(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.bg_card_hover,
            _ => p.bg_sunken,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: p.border_subtle,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn btn_nav_item(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            Some(Background::Color(p.bg_nav_selected))
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(Background::Color(p.bg_card_hover))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if active { p.brand } else { p.text_primary },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn btn_issue_card(
    p: Palette,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.bg_card_hover,
            _ => p.bg_card,
        };
        let border_color = if selected {
            p.brand
        } else if matches!(status, button::Status::Hovered) {
            p.border_strong
        } else {
            p.border_subtle
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: border_color,
                width: if selected { 2.0 } else { 1.0 },
                radius: 5.0.into(),
            },
            shadow: Shadow {
                color: p.shadow_color,
                offset: Vector::new(0.0, 1.0),
                blur_radius: 2.0,
            },
            ..Default::default()
        }
    }
}

pub fn btn_tab(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            p.bg_card
        } else if matches!(status, button::Status::Hovered) {
            p.bg_card_hover
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.brand } else { p.text_subtle },
            border: Border {
                color: if active {
                    p.border_subtle
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused { .. } => p.brand,
            text_input::Status::Hovered => p.border_strong,
            _ => p.border_subtle,
        };
        text_input::Style {
            background: Background::Color(p.bg_input),
            border: Border {
                color: border_color,
                width: if matches!(status, text_input::Status::Focused { .. }) {
                    1.5
                } else {
                    1.0
                },
                radius: 4.0.into(),
            },
            icon: p.text_subtlest,
            placeholder: p.text_subtlest,
            value: p.text_primary,
            selection: p.bg_nav_selected,
        }
    }
}

pub fn editor_style(p: Palette) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, status| {
        let border_color = match status {
            text_editor::Status::Focused { .. } => p.brand,
            text_editor::Status::Hovered => p.border_strong,
            _ => p.border_subtle,
        };
        text_editor::Style {
            background: Background::Color(p.bg_input),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 4.0.into(),
            },
            placeholder: p.text_subtlest,
            value: p.text_primary,
            selection: p.bg_nav_selected,
        }
    }
}

pub fn pick_list_style(p: Palette) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| {
        let bg = match status {
            pick_list::Status::Hovered | pick_list::Status::Opened { .. } => p.bg_card_hover,
            _ => p.bg_sunken,
        };
        pick_list::Style {
            text_color: p.text_primary,
            placeholder_color: p.text_subtlest,
            handle_color: p.text_subtle,
            background: Background::Color(bg),
            border: Border {
                color: p.border_subtle,
                width: 1.0,
                radius: 4.0.into(),
            },
        }
    }
}

pub fn pick_list_status_style(
    bg: Color,
    fg: Color,
) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, _| pick_list::Style {
        text_color: fg,
        placeholder_color: fg,
        handle_color: fg,
        background: Background::Color(bg),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
    }
}

pub fn slim_scrollable(p: Palette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut base = scrollable::default(theme, status);
        base.vertical_rail.scroller.background = Background::Color(p.border_strong);
        base.horizontal_rail.scroller.background = Background::Color(p.border_strong);
        base.vertical_rail.background = None;
        base.horizontal_rail.background = None;
        base
    }
}
