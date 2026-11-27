#![allow(dead_code)]

use iced::border;
use iced::widget::button;
use iced::{Background, Border, Color, Shadow, Vector};

// ─── Modern Unified Design System Tokens ────────────────────────────

pub const ACCENT_ORANGE: Color = Color::from_rgb(1.0, 0.333, 0.0); // #FF5500
pub const ACCENT_ORANGE_HOVER: Color = Color::from_rgb(1.0, 0.44, 0.12); // #FF701F
pub const ACCENT_ORANGE_ACTIVE: Color = Color::from_rgb(0.88, 0.28, 0.0); // #E04700

pub const GLASS_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.07);
pub const GLASS_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.13);
pub const GLASS_ACTIVE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.20);

pub const TEXT_PRIMARY: Color = Color::from_rgb(1.0, 1.0, 1.0);
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.70, 0.70, 0.72);
pub const TEXT_MUTED: Color = Color::from_rgb(0.48, 0.48, 0.50);

pub const BORDER_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.08);
pub const BORDER_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.18);
pub const BORDER_FOCUS: Color = Color::from_rgba(1.0, 0.333, 0.0, 0.55);

pub const DANGER_BG: Color = Color::from_rgba(0.9, 0.2, 0.2, 0.15);
pub const DANGER_HOVER: Color = Color::from_rgba(0.95, 0.25, 0.25, 0.28);
pub const DANGER_TEXT: Color = Color::from_rgb(1.0, 0.35, 0.35);

pub const RADIUS_PILL: f32 = 999.0;
pub const RADIUS_LG: f32 = 12.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_SM: f32 = 6.0;

// ─── Standardized Button Style Generators ──────────────────────────

/// Primary Action Button (Brand Orange, Solid Pill or Rounded, High Contrast).
pub fn primary_btn_style(status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(ACCENT_ORANGE)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow {
                color: Color::from_rgba(1.0, 0.333, 0.0, 0.25),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(ACCENT_ORANGE_HOVER)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow {
                color: Color::from_rgba(1.0, 0.333, 0.0, 0.40),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 12.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(ACCENT_ORANGE_ACTIVE)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.05))),
            text_color: TEXT_MUTED,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
    }
}

/// Secondary Action Button (Glass / Translucent with 1px border, Subtle Elevate).
pub fn secondary_btn_style(status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(GLASS_BG)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(GLASS_HOVER)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: BORDER_HOVER,
                width: 1.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 6.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(GLASS_ACTIVE)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: BORDER_HOVER,
                width: 1.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: None,
            text_color: TEXT_MUTED,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
    }
}

/// Ghost Button (Flat, Transparent until Hovered, for Toolbar & Navigation).
pub fn ghost_btn_style(status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: None,
            text_color: TEXT_SECONDARY,
            border: Border::default(),
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(GLASS_BG)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_MD),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(GLASS_HOVER)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_MD),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: None,
            text_color: TEXT_MUTED,
            border: Border::default(),
            shadow: Shadow::default(),
        },
    }
}

/// Filter Pill Chip (e.g. All, Tracks, Playlists, Artists).
pub fn pill_chip_style(active: bool, status: button::Status) -> button::Style {
    if active {
        button::Style {
            background: Some(Background::Color(TEXT_PRIMARY)),
            text_color: Color::BLACK,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 6.0,
            },
        }
    } else {
        match status {
            button::Status::Active => button::Style {
                background: Some(Background::Color(GLASS_BG)),
                text_color: TEXT_SECONDARY,
                border: Border {
                    color: BORDER_SUBTLE,
                    width: 1.0,
                    radius: border::Radius::from(RADIUS_PILL),
                },
                shadow: Shadow::default(),
            },
            button::Status::Hovered => button::Style {
                background: Some(Background::Color(GLASS_HOVER)),
                text_color: TEXT_PRIMARY,
                border: Border {
                    color: BORDER_HOVER,
                    width: 1.0,
                    radius: border::Radius::from(RADIUS_PILL),
                },
                shadow: Shadow::default(),
            },
            button::Status::Pressed => button::Style {
                background: Some(Background::Color(GLASS_ACTIVE)),
                text_color: TEXT_PRIMARY,
                border: Border {
                    color: BORDER_HOVER,
                    width: 1.0,
                    radius: border::Radius::from(RADIUS_PILL),
                },
                shadow: Shadow::default(),
            },
            button::Status::Disabled => button::Style {
                background: None,
                text_color: TEXT_MUTED,
                border: Border::default(),
                shadow: Shadow::default(),
            },
        }
    }
}

/// Circular Icon Action Button (e.g. Play/Pause, Shuffle, Repeat, Heart).
pub fn icon_btn_style(active: bool, accent_color: Option<Color>, status: button::Status) -> button::Style {
    let base_color = if active {
        accent_color.unwrap_or(ACCENT_ORANGE)
    } else {
        TEXT_SECONDARY
    };

    match status {
        button::Status::Active => button::Style {
            background: None,
            text_color: base_color,
            border: Border::default(),
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(GLASS_BG)),
            text_color: if active { base_color } else { TEXT_PRIMARY },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(GLASS_HOVER)),
            text_color: if active { base_color } else { TEXT_PRIMARY },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: None,
            text_color: TEXT_MUTED,
            border: Border::default(),
            shadow: Shadow::default(),
        },
    }
}

/// Circular Control Button (for Titlebar back/forward/home and Entity page actions).
pub fn circle_ctrl_btn_style(enabled: bool, active: bool, status: button::Status) -> button::Style {
    if !enabled {
        button::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.03))),
            text_color: TEXT_MUTED,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        }
    } else {
        match status {
            button::Status::Active => button::Style {
                background: Some(Background::Color(if active { GLASS_HOVER } else { GLASS_BG })),
                text_color: if active { ACCENT_ORANGE } else { TEXT_SECONDARY },
                border: Border {
                    color: if active { BORDER_FOCUS } else { BORDER_SUBTLE },
                    width: 1.0,
                    radius: border::Radius::from(RADIUS_PILL),
                },
                shadow: Shadow::default(),
            },
            button::Status::Hovered => button::Style {
                background: Some(Background::Color(GLASS_HOVER)),
                text_color: if active { ACCENT_ORANGE_HOVER } else { TEXT_PRIMARY },
                border: Border {
                    color: BORDER_HOVER,
                    width: 1.0,
                    radius: border::Radius::from(RADIUS_PILL),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
                    offset: Vector::new(0.0, 2.0),
                    blur_radius: 6.0,
                },
            },
            button::Status::Pressed => button::Style {
                background: Some(Background::Color(GLASS_ACTIVE)),
                text_color: TEXT_PRIMARY,
                border: Border {
                    color: BORDER_HOVER,
                    width: 1.0,
                    radius: border::Radius::from(RADIUS_PILL),
                },
                shadow: Shadow::default(),
            },
            button::Status::Disabled => button::Style {
                background: None,
                text_color: TEXT_MUTED,
                border: Border::default(),
                shadow: Shadow::default(),
            },
        }
    }
}

/// Context Menu & Dropdown Item Style.
pub fn menu_item_btn_style(status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: None,
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_SM),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(GLASS_HOVER)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_SM),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(GLASS_ACTIVE)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_SM),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: None,
            text_color: TEXT_MUTED,
            border: Border::default(),
            shadow: Shadow::default(),
        },
    }
}

/// Sidebar & Library List Row Button Style.
pub fn list_row_btn_style(status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: None,
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(RADIUS_MD),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(GLASS_HOVER)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: border::Radius::from(RADIUS_MD),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(GLASS_ACTIVE)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: border::Radius::from(RADIUS_MD),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: None,
            text_color: TEXT_MUTED,
            border: Border::default(),
            shadow: Shadow::default(),
        },
    }
}

/// Danger Button (Delete, Remove, Destructive).
pub fn danger_btn_style(status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(DANGER_BG)),
            text_color: DANGER_TEXT,
            border: Border {
                color: Color::from_rgba(0.9, 0.2, 0.2, 0.25),
                width: 1.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(DANGER_HOVER)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::from_rgba(0.95, 0.3, 0.3, 0.5),
                width: 1.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.9, 0.2, 0.2, 0.3),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(Color::from_rgba(0.85, 0.15, 0.15, 0.35))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::from_rgba(0.95, 0.3, 0.3, 0.6),
                width: 1.0,
                radius: border::Radius::from(RADIUS_PILL),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: None,
            text_color: TEXT_MUTED,
            border: Border::default(),
            shadow: Shadow::default(),
        },
    }
}

// ─── Animation Utilities ────────────────────────────────────────────

/// Computes a smooth sine-wave pulsating alpha between `min_alpha` and `max_alpha`.
/// `time_sec` is the elapsed time in seconds (e.g. from an app timestamp or animation tick).
pub fn pulse_alpha(time_sec: f32, speed_hz: f32, min_alpha: f32, max_alpha: f32) -> f32 {
    let sine = (time_sec * speed_hz * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    min_alpha + (max_alpha - min_alpha) * sine
}

/// Shimmer placeholder container style for skeleton loading states.
pub fn skeleton_card_style(pulse_alpha: f32, radius: f32) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, pulse_alpha))),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: border::Radius::from(radius),
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}
