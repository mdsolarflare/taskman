//! Theme palette mapping mirroring `frontend/src/themes.css`.

use gpui::{Hsla, Rgba, rgb, rgba};
use ichor::{ActiveTheme, ColorMap, ThemeState};

/// Resolved GPU-ready colors for the active theme.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_primary: Hsla,
    pub bg_secondary: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub border_color: Hsla,
    pub accent: Hsla,
    pub semantic_important: Hsla,
    pub semantic_important_stroke: Hsla,
    pub semantic_overdue: Hsla,
    pub grid_color: Hsla,
    pub edge_color: Hsla,
    pub backdrop: Hsla,
}

pub const ALL_NAMED_THEMES: [(ActiveTheme, &str); 5] = [
    (ActiveTheme::BananaCrisis, "Banana Crisis"),
    (ActiveTheme::ManhattanLagoon, "Manhattan Lagoon"),
    (ActiveTheme::BroodingBurg, "Brooding Burg"),
    (ActiveTheme::CarbonNoir, "Carbon Noir"),
    (ActiveTheme::MonochromeDystopia, "Monochrome Dystopia"),
];

pub fn theme_label(theme: ActiveTheme) -> &'static str {
    for (id, label) in ALL_NAMED_THEMES {
        if id == theme {
            return label;
        }
    }
    "Custom"
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn hex_alpha(value: u32) -> Hsla {
    rgba(value).into()
}

fn parse_css_color(input: &str, fallback: Hsla) -> Hsla {
    let s = input.trim();
    if let Some(hex_str) = s.strip_prefix('#') {
        if hex_str.len() == 6
            && let Ok(val) = u32::from_str_radix(hex_str, 16)
        {
            return rgb(val).into();
        }
        if hex_str.len() == 8
            && let Ok(val) = u32::from_str_radix(hex_str, 16)
        {
            return rgba(val).into();
        }
    }
    if let Some(inner) = s.strip_prefix("rgba(").and_then(|v| v.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4
            && let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
                parts[0].parse::<f32>(),
                parts[1].parse::<f32>(),
                parts[2].parse::<f32>(),
                parts[3].parse::<f32>(),
            )
        {
            return Rgba {
                r: (r / 255.0).clamp(0.0, 1.0),
                g: (g / 255.0).clamp(0.0, 1.0),
                b: (b / 255.0).clamp(0.0, 1.0),
                a: a.clamp(0.0, 1.0),
            }
            .into();
        }
    }
    fallback
}

fn palette_from_named(id: ActiveTheme) -> Palette {
    match id {
        ActiveTheme::BananaCrisis | ActiveTheme::Custom => Palette {
            bg_primary: hex(0xfffde7),
            bg_secondary: hex(0xfff9c4),
            text_primary: hex(0x4e342e),
            text_secondary: hex(0x8d6e63),
            border_color: hex(0xffe082),
            accent: hex(0xf57f17),
            semantic_important: hex(0xfff3e0),
            semantic_important_stroke: hex(0xff8f00),
            semantic_overdue: hex(0xd84315),
            grid_color: hex(0xfff8e1),
            edge_color: hex(0xb0bec5),
            backdrop: hex_alpha(0x4e342e66),
        },
        ActiveTheme::ManhattanLagoon => Palette {
            bg_primary: hex(0xeff6ff),
            bg_secondary: hex(0xffffff),
            text_primary: hex(0x1e3a5f),
            text_secondary: hex(0x64748b),
            border_color: hex(0xcbd5e1),
            accent: hex(0x1d4ed8),
            semantic_important: hex(0xe8f5e9),
            semantic_important_stroke: hex(0x2e7d32),
            semantic_overdue: hex(0xb71c1c),
            grid_color: hex(0xe3f2fd),
            edge_color: hex(0x90a4ae),
            backdrop: hex_alpha(0x1e3a5f59),
        },
        ActiveTheme::BroodingBurg => Palette {
            bg_primary: hex(0x2d1b1e),
            bg_secondary: hex(0x3d2b2e),
            text_primary: hex(0xf5e6e8),
            text_secondary: hex(0xc4a0a4),
            border_color: hex(0x5d3b3f),
            accent: hex(0xef6c7a),
            semantic_important: hex(0x4e3435),
            semantic_important_stroke: hex(0xe65100),
            semantic_overdue: hex(0xff5252),
            grid_color: hex(0x362022),
            edge_color: hex(0x78909c),
            backdrop: hex_alpha(0x00000099),
        },
        ActiveTheme::CarbonNoir => Palette {
            bg_primary: hex(0x1a1a1a),
            bg_secondary: hex(0x2a2a2a),
            text_primary: hex(0xd4d4d4),
            text_secondary: hex(0x9a9a9a),
            border_color: hex(0x3a3a3a),
            accent: hex(0xb0b0b0),
            semantic_important: hex(0x333333),
            semantic_important_stroke: hex(0x757575),
            semantic_overdue: hex(0xef5350),
            grid_color: hex(0x252525),
            edge_color: hex(0x606060),
            backdrop: hex_alpha(0x000000b3),
        },
        ActiveTheme::MonochromeDystopia => Palette {
            bg_primary: hex(0xffffff),
            bg_secondary: hex(0xf5f5f5),
            text_primary: hex(0x000000),
            text_secondary: hex(0x666666),
            border_color: hex(0x000000),
            accent: hex(0x333333),
            semantic_important: hex(0xe0e0e0),
            semantic_important_stroke: hex(0x000000),
            semantic_overdue: hex(0x000000),
            grid_color: hex(0xe8e8e8),
            edge_color: hex(0x666666),
            backdrop: hex_alpha(0x00000066),
        },
    }
}

fn palette_from_map(map: &ColorMap, fallback: Palette) -> Palette {
    Palette {
        bg_primary: parse_css_color(&map.bg_primary, fallback.bg_primary),
        bg_secondary: parse_css_color(&map.bg_secondary, fallback.bg_secondary),
        text_primary: parse_css_color(&map.text_primary, fallback.text_primary),
        text_secondary: parse_css_color(&map.text_secondary, fallback.text_secondary),
        border_color: parse_css_color(&map.border_color, fallback.border_color),
        accent: parse_css_color(&map.accent, fallback.accent),
        semantic_important: parse_css_color(&map.semantic_important, fallback.semantic_important),
        semantic_important_stroke: parse_css_color(
            &map.semantic_important_stroke,
            fallback.semantic_important_stroke,
        ),
        semantic_overdue: parse_css_color(&map.semantic_overdue, fallback.semantic_overdue),
        grid_color: parse_css_color(&map.grid_color, fallback.grid_color),
        edge_color: parse_css_color(&map.edge_color, fallback.edge_color),
        backdrop: parse_css_color(&map.backdrop, fallback.backdrop),
    }
}

pub fn resolve_palette(theme: &ThemeState) -> Palette {
    let fallback = palette_from_named(theme.active);
    if theme.active == ActiveTheme::Custom
        && let Some(ref map) = theme.custom_colors
    {
        return palette_from_map(map, fallback);
    }
    fallback
}
