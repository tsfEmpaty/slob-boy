//! Slob Boy's built-in palette library: (category, name, colours as 0xRRGGBB).
//!
//! "Retro Hardware" lists the documented colour sets of classic computers and
//! consoles; every other palette is designed for Slob Boy. Colours run roughly
//! from dark to light so colour depth keeps the darkest tones first.

pub const BUILTIN: &[(&str, &str, &[u32])] = &[
    // ---------------------------------------------------------------- Monochrome
    ("Monochrome", "Grayscale", &[0x000000, 0xFFFFFF]),
    ("Monochrome", "Gray 4", &[0x000000, 0x555555, 0xAAAAAA, 0xFFFFFF]),
    ("Monochrome", "Gray 8", &[0x000000, 0x242424, 0x494949, 0x6D6D6D, 0x929292, 0xB6B6B6, 0xDBDBDB, 0xFFFFFF]),
    ("Monochrome", "Ink and Paper", &[0x1A1A1A, 0xF4EFE1]),
    ("Monochrome", "Night Mode", &[0x0D1117, 0xC9D1D9]),
    ("Monochrome", "Sepia", &[0x2B1D0E, 0x5C3D1E, 0x8F6A3F, 0xC4A57A, 0xF1E6CF]),
    ("Monochrome", "Phosphor Green", &[0x000D00, 0x008F11, 0x33FF66]),
    ("Monochrome", "Phosphor Amber", &[0x1A0D00, 0xB36B00, 0xFFB000]),
    // ---------------------------------------------------------------- Retro Hardware
    ("Retro Hardware", "Game Handheld", &[0x081820, 0x346856, 0x88C070, 0xE0F8D0]),
    ("Retro Hardware", "CGA Cyan Magenta", &[0x000000, 0x55FFFF, 0xFF55FF, 0xFFFFFF]),
    ("Retro Hardware", "CGA Green Red", &[0x000000, 0x55FF55, 0xFF5555, 0xFFFF55]),
    (
        "Retro Hardware",
        "EGA 16",
        &[
            0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA, 0x555555, 0x5555FF,
            0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF,
        ],
    ),
    (
        "Retro Hardware",
        "Commodore 64",
        &[
            0x000000, 0x626262, 0x898989, 0xADADAD, 0xFFFFFF, 0x9F4E44, 0xCB7E75, 0x6D5412, 0xA1683C, 0xC9D487,
            0x9AE29B, 0x5CAB5E, 0x6ABFC6, 0x887ECB, 0x50459B, 0xA057A3,
        ],
    ),
    (
        "Retro Hardware",
        "ZX Spectrum",
        &[
            0x000000, 0x0000D7, 0xD70000, 0xD700D7, 0x00D700, 0x00D7D7, 0xD7D700, 0xD7D7D7, 0x0000FF, 0xFF0000,
            0xFF00FF, 0x00FF00, 0x00FFFF, 0xFFFF00, 0xFFFFFF,
        ],
    ),
    ("Retro Hardware", "Teletext", &[0x000000, 0xFF0000, 0x00FF00, 0xFFFF00, 0x0000FF, 0xFF00FF, 0x00FFFF, 0xFFFFFF]),
    (
        "Retro Hardware",
        "Apple Lo-Res",
        &[
            0x000000, 0x722640, 0x40337F, 0xE434FE, 0x0E5940, 0x808080, 0x1B9AFE, 0xBFB3FF, 0x404C00, 0xE46501,
            0xF1A6BF, 0x1BCB01, 0xBFCC80, 0x8DD9BF, 0xFFFFFF,
        ],
    ),
    (
        "Retro Hardware",
        "Classic Desktop 16",
        &[
            0x000000, 0x404040, 0x808080, 0xC0C0C0, 0xFFFFFF, 0xDD0907, 0xF20884, 0x4700A5, 0x0000D3, 0x02ABEA,
            0x1FB714, 0x006412, 0x562C05, 0x90713A, 0xFF6403, 0xFBF305,
        ],
    ),
    ("Retro Hardware", "Print CMYK", &[0x000000, 0x00AEEF, 0xEC008C, 0xFFF200, 0xFFFFFF]),
    // ---------------------------------------------------------------- Neon
    ("Neon", "Neon Arcade", &[0x0B0B1A, 0x2A0A4A, 0xFF2A6D, 0x05D9E8, 0xFFD319, 0xD1F7FF]),
    ("Neon", "Synth Dusk", &[0x1A1033, 0x3D1A5B, 0x8C2F8C, 0xE8467C, 0xFF9E64, 0xFFE29A]),
    ("Neon", "Laser Grid", &[0x000000, 0x3B0066, 0xFF00A0, 0x00F0FF, 0xFFFFFF]),
    ("Neon", "Cyber Lime", &[0x07090C, 0x1F2D1A, 0x4C7A1C, 0xA7F432, 0xF2FFE6]),
    ("Neon", "Hot Plasma", &[0x120012, 0x5B0B5B, 0xB0186A, 0xFF4D4D, 0xFFA64D, 0xFFEF8A]),
    ("Neon", "Aurora", &[0x050A1A, 0x14325C, 0x1F7A8C, 0x3DDC97, 0xB8F2E6, 0xF4FFFD]),
    ("Neon", "Arcade Night", &[0x0A0A12, 0x1C1C3A, 0x6B2FFF, 0xFF3EA5, 0x00E5A0, 0xFFF35C, 0xFFFFFF]),
    // ---------------------------------------------------------------- Nature
    ("Nature", "Moss", &[0x1C2416, 0x33402A, 0x556B3B, 0x8AA05A, 0xC6D49A]),
    ("Nature", "Ocean Deep", &[0x03122B, 0x0B3A63, 0x13698F, 0x3FA7C4, 0xA6E1EA]),
    ("Nature", "Desert Dunes", &[0x3B2418, 0x7A4A2A, 0xC4824A, 0xE8B77A, 0xF6E4C3]),
    ("Nature", "Autumn Leaf", &[0x2A130B, 0x6B2A12, 0xB5541B, 0xE39A3B, 0xF2D38C]),
    ("Nature", "Glacier", &[0x0E1A24, 0x2F4A5E, 0x6F93A8, 0xB9D3DF, 0xF4FBFF]),
    ("Nature", "Meadow", &[0x20301A, 0x3F6B2A, 0x7FB04A, 0xC8E07A, 0xFFF7C2]),
    ("Nature", "Volcanic", &[0x0F0A0A, 0x3A1210, 0x8A1C10, 0xE0461A, 0xFFB347]),
    ("Nature", "Twilight Lake", &[0x101426, 0x283357, 0x5A5F8F, 0x9A8FB5, 0xE3C9D6, 0xFFF1E0]),
    // ---------------------------------------------------------------- Soft
    ("Soft", "Cotton Candy", &[0x3A2F4A, 0x8D6FA8, 0xF0A6CA, 0xB8E0F6, 0xFFF5FB]),
    ("Soft", "Mint Cream", &[0x23383A, 0x4F8A83, 0x9FD8C3, 0xE6F7EE]),
    ("Soft", "Peach Fuzz", &[0x3D2A2A, 0xA2625B, 0xF4A48C, 0xFFD6B8, 0xFFF3E6]),
    ("Soft", "Lavender Fog", &[0x2C2638, 0x5E5478, 0x9E93C0, 0xD6CFEE, 0xF7F4FF]),
    ("Soft", "Sorbet", &[0x2E2233, 0xE86A92, 0xF7C59F, 0xC2E7D9, 0xFDFCDC]),
    // ---------------------------------------------------------------- Duotone
    ("Duotone", "Riso Blue", &[0x1D3C8C, 0xF2F0E6]),
    ("Duotone", "Riso Pink", &[0xB0005F, 0xFBEFE9]),
    ("Duotone", "Fire", &[0x3A0000, 0xFFB000]),
    ("Duotone", "Cyanotype", &[0x0A2F6B, 0xE6EEF7]),
    ("Duotone", "Matcha", &[0x2E3B1F, 0xD9E4C0]),
    ("Duotone", "Bubblegum Ink", &[0x24123A, 0xFF9ED2]),
];
