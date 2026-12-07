//! Map themes: the colours the canvas draws maps in, apart from the chrome around them.
//!
//! Each theme colours every map layer: maze cells and walls, dungeon tiles, city tiles by
//! road class and building height, and the start, goal, route and hover marks. TRON neon
//! adds a glow under the walls, drawn as wide translucent strokes so it works on every
//! backend, WebGL included.

use amaze::city::{CityTile, RoadClass};
use amaze::dungeon::TileType;
use eframe::egui::Color32;

/// A named map theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MapTheme {
    /// White lines on drafting blue.
    #[default]
    Blueprint,
    /// Navy ink on warm paper.
    Ink,
    /// Cyan and magenta light on black, with a glow.
    Tron,
    /// Top-down streets: asphalt, yellow lines and saturated roofs.
    Gta,
    /// The original grey checkerboard with black walls.
    Classic,
}

impl MapTheme {
    /// Every theme, in switcher order.
    pub(crate) const ALL: [Self; 5] = [
        Self::Blueprint,
        Self::Ink,
        Self::Tron,
        Self::Gta,
        Self::Classic,
    ];

    /// Returns the name shown in the switcher.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Blueprint => "Blueprint",
            Self::Ink => "Ink",
            Self::Tron => "TRON neon",
            Self::Gta => "Top-down streets",
            Self::Classic => "Classic",
        }
    }

    /// Returns the id used in links.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Blueprint => "blueprint",
            Self::Ink => "ink",
            Self::Tron => "tron",
            Self::Gta => "streets",
            Self::Classic => "classic",
        }
    }

    /// Returns the theme with link id `id`.
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.id() == id)
    }

    /// Returns the theme's colours.
    pub(crate) const fn palette(self) -> &'static MapPalette {
        match self {
            Self::Blueprint => &BLUEPRINT,
            Self::Ink => &INK,
            Self::Tron => &TRON,
            Self::Gta => &STREETS,
            Self::Classic => &CLASSIC,
        }
    }
}

/// The colours of one map theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapPalette {
    /// Behind the map.
    pub(crate) backdrop: Color32,
    /// Maze cells, alternating as a checkerboard, and hex cells in three shades.
    pub(crate) cells: [Color32; 3],
    /// Maze walls.
    pub(crate) wall: Color32,
    /// Halo under the walls, for themes that glow.
    pub(crate) glow: Option<Color32>,
    /// Dungeon tiles: empty, wall, floor and water.
    pub(crate) tiles: [Color32; 4],
    /// The dungeon exit.
    pub(crate) exit: Color32,
    /// City roads from highway to alley.
    pub(crate) roads: [Color32; 4],
    /// City ground, sidewalk, park, water, plaza and town wall.
    pub(crate) ground: [Color32; 6],
    /// Building roofs, picked per building by its height.
    pub(crate) roofs: [Color32; 4],
    /// The picked start.
    pub(crate) start: Color32,
    /// The picked goal.
    pub(crate) goal: Color32,
    /// Cells on the route between start and goal.
    pub(crate) route: Color32,
    /// The cell under the pointer.
    pub(crate) hover: Color32,
}

impl MapPalette {
    /// Returns the fill of the maze cell in column `x`, row `y`.
    pub(crate) fn checker(&self, x: usize, y: usize) -> Color32 {
        self.cells[(x + y) % 2]
    }

    /// Returns the fill of a dungeon tile.
    pub(crate) const fn tile(&self, tile: TileType) -> Color32 {
        match tile {
            TileType::Empty => self.tiles[0],
            TileType::Wall => self.tiles[1],
            TileType::Floor => self.tiles[2],
            TileType::Water => self.tiles[3],
        }
    }

    /// Returns the fill of a city tile; taller buildings get lighter roofs.
    pub(crate) fn city(&self, tile: CityTile) -> Color32 {
        match tile {
            CityTile::Empty => self.ground[0],
            CityTile::Road(class) => {
                self.roads[match class {
                    RoadClass::Highway => 0,
                    RoadClass::Arterial => 1,
                    RoadClass::Street => 2,
                    RoadClass::Alley => 3,
                }]
            }
            CityTile::Sidewalk => self.ground[1],
            CityTile::Building { height, .. } => {
                let roof = self.roofs[usize::from(height) % self.roofs.len()];
                let lift = f32::from(height.min(12)) / 12.0;
                roof.lerp_to_gamma(Color32::WHITE, lift * 0.25)
            }
            CityTile::Park => self.ground[2],
            CityTile::Water => self.ground[3],
            CityTile::Plaza => self.ground[4],
            CityTile::Wall => self.ground[5],
        }
    }
}

/// Shorthand for an opaque colour from its hex code.
const fn hex(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// White lines on drafting blue.
const BLUEPRINT: MapPalette = MapPalette {
    backdrop: hex(0x17_3F_70),
    cells: [hex(0x1D_4E_89), hex(0x20_53_8F), hex(0x23_57_94)],
    wall: hex(0xEA_F2_FF),
    glow: None,
    tiles: [
        hex(0x14_3A_67),
        hex(0x9F_C2_EB),
        hex(0x1D_4E_89),
        hex(0x2E_7B_C4),
    ],
    exit: hex(0xFF_D5_4A),
    roads: [
        hex(0xEA_F2_FF),
        hex(0xC9_DC_F3),
        hex(0xA4_C3_E9),
        hex(0x82_AB_DD),
    ],
    ground: [
        hex(0x16_43_78),
        hex(0x2A_60_9E),
        hex(0x2D_6E_8C),
        hex(0x12_35_5F),
        hex(0x3A_70_AE),
        hex(0x9F_C2_EB),
    ],
    roofs: [
        hex(0x24_59_9A),
        hex(0x2B_63_A6),
        hex(0x21_52_90),
        hex(0x31_6B_AE),
    ],
    start: hex(0xFF_D5_4A),
    goal: hex(0xFF_8A_65),
    route: hex(0x7F_D3_FF),
    hover: Color32::from_rgba_premultiplied(0x40, 0x40, 0x40, 0x40),
};

/// Navy ink on warm paper.
const INK: MapPalette = MapPalette {
    backdrop: hex(0xE8_E2_D5),
    cells: [hex(0xF3_EF_E6), hex(0xEE_E9_DE), hex(0xE9_E3_D7)],
    wall: hex(0x1F_2A_44),
    glow: None,
    tiles: [
        hex(0xD9_D2_C3),
        hex(0x1F_2A_44),
        hex(0xF3_EF_E6),
        hex(0x8F_A9_C9),
    ],
    exit: hex(0xC2_41_3A),
    roads: [
        hex(0x1F_2A_44),
        hex(0x3B_46_60),
        hex(0x5A_64_79),
        hex(0x7D_85_97),
    ],
    ground: [
        hex(0xE6_E0_D2),
        hex(0xD9_D2_C3),
        hex(0xA9_B9_8F),
        hex(0x8F_A9_C9),
        hex(0xEC_E5_D3),
        hex(0x5A_4A_3A),
    ],
    roofs: [
        hex(0xC9_BF_AA),
        hex(0xBF_B3_9B),
        hex(0xD2_C8_B3),
        hex(0xB5_A9_91),
    ],
    start: hex(0xC2_41_3A),
    goal: hex(0x1F_5F_AE),
    route: hex(0xE8_B0_4B),
    hover: Color32::from_rgba_premultiplied(0x0F, 0x15, 0x20, 0x20),
};

/// Cyan and magenta light on black.
const TRON: MapPalette = MapPalette {
    backdrop: hex(0x05_07_0D),
    cells: [hex(0x07_0B_14), hex(0x09_0E_19), hex(0x0B_11_1D)],
    wall: hex(0x00_E5_FF),
    glow: Some(Color32::from_rgba_premultiplied(0x00, 0x2E, 0x33, 0x33)),
    tiles: [
        hex(0x05_07_0D),
        hex(0x00_B8_D4),
        hex(0x0B_14_24),
        hex(0x3D_1F_A8),
    ],
    exit: hex(0xFF_2B_D6),
    roads: [
        hex(0xFF_2B_D6),
        hex(0x00_E5_FF),
        hex(0x00_A3_B8),
        hex(0x00_6C_7A),
    ],
    ground: [
        hex(0x05_07_0D),
        hex(0x0E_1A_2A),
        hex(0x0E_2A_22),
        hex(0x1A_0F_45),
        hex(0x14_24_3A),
        hex(0x00_B8_D4),
    ],
    roofs: [
        hex(0x0B_14_24),
        hex(0x0F_1B_30),
        hex(0x12_20_38),
        hex(0x0D_17_2A),
    ],
    start: hex(0xFF_2B_D6),
    goal: hex(0xFF_E6_00),
    route: hex(0x7A_F7_FF),
    hover: Color32::from_rgba_premultiplied(0x00, 0x39, 0x40, 0x40),
};

/// Top-down streets: asphalt, yellow lines and saturated roofs.
const STREETS: MapPalette = MapPalette {
    backdrop: hex(0x2B_2E_33),
    cells: [hex(0x4A_4E_55), hex(0x45_49_50), hex(0x41_45_4C)],
    wall: hex(0xF2_C2_30),
    glow: None,
    tiles: [
        hex(0x2B_2E_33),
        hex(0xB5_48_3B),
        hex(0x5C_61_69),
        hex(0x2F_6F_A8),
    ],
    exit: hex(0xF2_C2_30),
    roads: [
        hex(0x3E_42_48),
        hex(0x4A_4F_56),
        hex(0x56_5B_63),
        hex(0x62_67_6F),
    ],
    ground: [
        hex(0x2B_33_2B),
        hex(0xA7_A3_9A),
        hex(0x4E_9A_3A),
        hex(0x2F_6F_A8),
        hex(0xC9_BD_98),
        hex(0x6B_5B_4A),
    ],
    roofs: [
        hex(0xB5_48_3B),
        hex(0x3B_7D_B5),
        hex(0xC9_A2_27),
        hex(0x5E_8F_3E),
    ],
    start: hex(0xF2_C2_30),
    goal: hex(0x3B_B5_4A),
    route: hex(0xF2_7A_30),
    hover: Color32::from_rgba_premultiplied(0x40, 0x40, 0x40, 0x40),
};

/// The original grey checkerboard with black walls.
const CLASSIC: MapPalette = MapPalette {
    backdrop: hex(0x1B_21_2C),
    cells: [hex(0xF0_F0_F0), hex(0xDC_DC_DC), hex(0xD8_D8_D8)],
    wall: Color32::BLACK,
    glow: None,
    tiles: [
        hex(0x0A_0A_0A),
        hex(0x28_28_28),
        hex(0xDC_DC_C8),
        hex(0x3C_6E_AA),
    ],
    exit: hex(0xFF_D7_00),
    roads: [
        hex(0x4A_4E_55),
        hex(0x5C_61_69),
        hex(0x70_75_7D),
        hex(0x86_8A_90),
    ],
    ground: [
        hex(0x2B_33_2B),
        hex(0xB8_B4_A8),
        hex(0x5E_9B_4F),
        hex(0x3C_6E_AA),
        hex(0xD8_CC_A8),
        hex(0x6B_5B_4A),
    ],
    roofs: [
        hex(0x8E_5A_46),
        hex(0x96_5E_49),
        hex(0x9E_62_4C),
        hex(0xA6_66_4F),
    ],
    start: hex(0xFF_C8_C8),
    goal: hex(0xC8_C8_FF),
    route: hex(0xB4_E6_B4),
    hover: hex(0xFF_FF_C8),
};

/// Tests of the themes.
#[cfg(test)]
mod tests {
    use super::*;

    /// Every theme round-trips through its link id, and ids are unique.
    #[test]
    fn ids_round_trip() {
        for theme in MapTheme::ALL {
            assert_eq!(MapTheme::from_id(theme.id()), Some(theme));
        }
    }

    /// Start, goal and route are three different colours in every theme, so the route
    /// never hides an end.
    #[test]
    fn marks_differ() {
        for theme in MapTheme::ALL {
            let p = theme.palette();
            assert!(
                p.start != p.goal && p.start != p.route && p.goal != p.route,
                "{}",
                theme.name()
            );
        }
    }

    /// Translucent colours are valid premultiplied values: no channel above alpha.
    #[test]
    fn hovers_are_premultiplied() {
        for theme in MapTheme::ALL {
            let [r, g, b, a] = theme.palette().hover.to_array();
            assert!(r.max(g).max(b) <= a || a == 255, "{}", theme.name());
        }
    }

    /// Walls stand out from the cells in every theme.
    #[test]
    fn walls_contrast_with_cells() {
        let luma = |c: Color32| {
            0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b())
        };
        for theme in MapTheme::ALL {
            let palette = theme.palette();
            for cell in palette.cells {
                let gap = (luma(palette.wall) - luma(cell)).abs();
                assert!(gap > 80.0, "{}: {gap}", theme.name());
            }
        }
    }
}
