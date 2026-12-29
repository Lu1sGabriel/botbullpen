//! The only colors of the art. A color is never written in a drawing: it says the material and how much light it
//! gets, so that skin, hair and clothes change without a new drawing.

use serde::Serialize;

/// How much light a pixel gets. The last one is for outlines: dark, but with the tint of the material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Tone {
    Light,
    Base,
    Shade,
    Deep,
    Line,
}

impl Tone {
    /// The same surface when it looks away from the light. Only an outline is as dark as an outline.
    pub(super) fn darker(self) -> Self {
        match self {
            Self::Light => Self::Base,
            Self::Base => Self::Shade,
            Self::Shade | Self::Deep => Self::Deep,
            Self::Line => Self::Line,
        }
    }
}

/// What something is made of, or its color. The ones that the user can choose for a person are stored by name in the settings
/// file, so their names cannot change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Material {
    // Skin.
    Porcelain,
    Honey,
    Amber,
    Bronze,
    Umber,
    // Hair.
    Raven,
    Chestnut,
    Wheat,
    Copper,
    Silver,
    Berry,
    // Clothes.
    Plum,
    Ocean,
    Coral,
    Mustard,
    Mint,
    Denim,
    Charcoal,
    Leather,
    Linen,
    // The office.
    Oak,
    Walnut,
    // One wall for each kind of room, and more for the implementers.
    Blush,
    Butter,
    Mist,
    Sage,
    Lavender,
    Aqua,
    Stone,
    Steel,
    Night,
    Foliage,
    Clay,
    Paper,
    Lagoon,
    Glow,
    // Screens and small lights.
    CodeGreen,
    CodePink,
    // The street. Softer than the office, so that nothing outside asks for attention.
    Asphalt,
    Pavement,
    Kerb,
    RoadPaint,
    RoadYellow,
    Lawn,
    Leaves,
    Pine,
    Petals,
    Blossom,
    Water,
    Clayground,
    Cream,
    PaleBlue,
    Rose,
    Brick,
    RoofTile,
    Panes,
    CarRed,
    CarBlue,
    TailLight,

    // The three styles.
    Concrete,
    Chalk,
    Ebony,
    Lime,
    Birch,
    Tangerine,
    Slate,
    Navy,
    Graphite,
    Fog,
    Espresso,
    Abyss,
    Dusk,
    Foam,
    Pearl,
    Cyan,
    Magenta,

    // The computer in the icon of the program.
    Plastic,

    // Not solid.
    Pane,
    Smoke,
    CyanLight,
    MagentaLight,
    CoolLight,
    SunPatch,
    Shadow,
    Glass,
    Halo,
    ScreenLight,
}

/// One pixel of a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ink {
    pub(super) material: Material,
    pub(super) tone: Tone,
}

impl Material {
    pub(super) fn light(self) -> Ink {
        self.with(Tone::Light)
    }

    pub(super) fn base(self) -> Ink {
        self.with(Tone::Base)
    }

    pub(super) fn shade(self) -> Ink {
        self.with(Tone::Shade)
    }

    pub(super) fn deep(self) -> Ink {
        self.with(Tone::Deep)
    }

    pub(super) fn line(self) -> Ink {
        self.with(Tone::Line)
    }

    pub(super) fn with(self, tone: Tone) -> Ink {
        Ink {
            material: self,
            tone,
        }
    }

    /// From the lightest to the outline, as `0xRRGGBB`.
    fn ramp(self) -> [u32; 5] {
        match self {
            Self::Porcelain => [0xff_e6d2, 0xfb_ceb0, 0xe5_a688, 0xc9_836c, 0x7c_4340],
            Self::Honey => [0xfa_d6a5, 0xe9_b27c, 0xca_8a5a, 0xa6_6a45, 0x65_382c],
            Self::Amber => [0xf3_c594, 0xdb_a06d, 0xba_7e50, 0x95_6140, 0x58_342b],
            Self::Bronze => [0xd8_9d6c, 0xb9_7b4d, 0x96_5b39, 0x77_442e, 0x45_2523],
            Self::Umber => [0xa0_6b4a, 0x7f_4f38, 0x63_3a2d, 0x4b_2a25, 0x2a_171b],
            Self::Raven => [0x5b_5f86, 0x3a_3a58, 0x2b_2942, 0x20_1d33, 0x15_1225],
            Self::Chestnut => [0xb0_6c40, 0x82_482c, 0x63_3322, 0x4a_241c, 0x2d_1518],
            Self::Wheat => [0xff_e59a, 0xf0_c25c, 0xcf_963e, 0xa8_7030, 0x65_3d25],
            Self::Copper => [0xff_a95c, 0xdb_7236, 0xb0_4f2a, 0x85_3724, 0x4f_1f20],
            Self::Silver => [0xcf_ccdc, 0x96_93aa, 0x76_738d, 0x5b_5873, 0x32_2f49],
            Self::Berry => [0xf2_88b0, 0xc9_4f85, 0x9f_3a72, 0x7a_2d5f, 0x45_1a3c],
            Self::Plum => [0xb6_73ad, 0x8c_4c8c, 0x6b_3773, 0x51_295c, 0x30_1840],
            Self::Ocean => [0x74_bdf0, 0x3f_8bd6, 0x2f_69b4, 0x26_4f8e, 0x18_2c58],
            Self::Coral => [0xff_a585, 0xf1_7359, 0xcc_5049, 0xa2_3a42, 0x5a_1f30],
            Self::Mustard => [0xff_e07a, 0xf7_b93e, 0xd9_8d2c, 0xb0_6a26, 0x63_3720],
            Self::Mint => [0xa6_ebc6, 0x5f_c9a0, 0x3f_9f87, 0x2f_7b72, 0x1b_4249],
            Self::Denim => [0x73_90c4, 0x52_70a8, 0x3f_568a, 0x31_426e, 0x1d_2546],
            Self::Charcoal => [0x74_728c, 0x55_536e, 0x41_3f59, 0x31_2f47, 0x1d_1b30],
            Self::Leather => [0xb5_764c, 0x8a_5236, 0x69_3b2b, 0x4d_2a23, 0x2d_181a],
            Self::Linen => [0xff_ffff, 0xf6_eee4, 0xd9_cbc6, 0xb5_a4a8, 0x6a_5866],
            Self::Oak => [0xf6_c98a, 0xe8_b273, 0xd3_985d, 0xb6_7b49, 0x6d_4230],
            Self::Walnut => [0xc9_8a5c, 0xa5_6a45, 0x83_5037, 0x64_3b2d, 0x3b_2122],
            Self::Blush => [0xff_e6cf, 0xf9_d3b8, 0xe6_b39d, 0xcd_938a, 0x7d_4c58],
            Self::Butter => [0xff_f3cc, 0xfb_e2a2, 0xe7_c582, 0xcb_a36e, 0x7b_5a45],
            Self::Mist => [0xe6_f2f8, 0xc5_dfee, 0xa6_c5da, 0x89_a8c5, 0x4d_6284],
            Self::Sage => [0xe8_f5e0, 0xcb_e5c4, 0xab_cbaa, 0x8b_ae93, 0x4b_6a5e],
            Self::Lavender => [0xef_e8f9, 0xd8_cdee, 0xba_acd9, 0x9c_8dc1, 0x5a_4e81],
            Self::Aqua => [0xdd_f6f0, 0xb7_e6de, 0x96_cdc8, 0x78_b0b2, 0x40_676f],
            Self::Stone => [0xf1_ece6, 0xe0_d8d3, 0xc7_bdbd, 0xaa_a0a8, 0x5f_5869],
            Self::Steel => [0xdf_e6f0, 0xb4_bfd2, 0x8b_96b0, 0x68_718e, 0x37_3b56],
            Self::Night => [0x4a_5487, 0x2c_3260, 0x20_244a, 0x18_1a38, 0x10_0f26],
            Self::Foliage => [0x9f_dc6a, 0x5f_b653, 0x3b_8f4d, 0x2a_6e47, 0x17_3b35],
            Self::Clay => [0xf3_a070, 0xd9_7a50, 0xb3_5a40, 0x8d_4236, 0x50_242b],
            Self::Paper => [0xff_ffff, 0xfd_f8ee, 0xdc_d6e0, 0xb3_acc4, 0x5d_567a],
            Self::Lagoon => [0x7f_d0c8, 0x46_a3a8, 0x31_7f8c, 0x26_6070, 0x17_364a],
            Self::Glow => [0xff_fbe0, 0xff_eb9c, 0xff_cc5e, 0xf7_9f3d, 0x7a_3f22],
            Self::CodeGreen => [0xd2_ffd8, 0x86_f2b0, 0x4c_c794, 0x3a_9b83, 0x20_244a],
            Self::CodePink => [0xff_d2e4, 0xff_96bd, 0xdb_6a9f, 0xa8_4e88, 0x20_244a],
            Self::Asphalt => [0x94_99a8, 0x82_8797, 0x74_7989, 0x63_6879, 0x3d_4153],
            Self::Pavement => [0xe4_dfd8, 0xd4_cdc7, 0xc4_bcb8, 0xab_a3a5, 0x6a_6270],
            Self::Kerb => [0xf2_eee7, 0xdf_d9d2, 0xb9_b2b1, 0x97_9095, 0x5f_5869],
            Self::RoadPaint => [0xf6_f4ee, 0xe6_e4e0, 0xcf_cdce, 0xb0_aeb4, 0x6b_6a78],
            Self::RoadYellow => [0xf6_dc8c, 0xe8_c566, 0xcb_a750, 0xa8_8745, 0x6b_5434],
            Self::Lawn => [0xa8_cb8c, 0x96_bd80, 0x86_ae75, 0x70_9a6b, 0x43_6552],
            Self::Leaves => [0xa5_cd80, 0x79_ad69, 0x58_8f5e, 0x42_7354, 0x25_4840],
            Self::Pine => [0x86_b98c, 0x5f_9a7b, 0x47_7d6c, 0x36_635d, 0x1f_3e42],
            Self::Petals => [0xff_eaa0, 0xf4_cf66, 0xdc_ad4c, 0xba_8a42, 0x6e_4c30],
            Self::Blossom => [0xee_ccdc, 0xd8_aac2, 0xb9_89a8, 0x97_6d8e, 0x57_3f5c],
            Self::Water => [0xd2_ecf2, 0xa2_d2e2, 0x86_bcd2, 0x6d_a3be, 0x3c_6484],
            Self::Clayground => [0xd9_a287, 0xc9_8d74, 0xb8_7a66, 0x9c_6659, 0x5c_3a3c],
            Self::Cream => [0xf6_ebd8, 0xe9_dac0, 0xd2_bfa6, 0xb5_a18e, 0x6b_5a5c],
            Self::PaleBlue => [0xd0_dfe8, 0xb8_ccd9, 0x9f_b4c6, 0x84_99b0, 0x4a_5c76],
            Self::Rose => [0xee_d2c6, 0xdf_bbae, 0xc5_9e97, 0xa6_8182, 0x5f_4655],
            Self::Brick => [0xd8_a591, 0xc3_8876, 0xa8_6f63, 0x8a_5853, 0x4c_2d39],
            Self::RoofTile => [0xdf_9c7a, 0xcb_8264, 0xb0_6a55, 0x91_544a, 0x52_2d34],
            Self::Panes => [0xc4_dae8, 0x9b_bad0, 0x7f_a0bb, 0x67_87a5, 0x3d_5272],
            Self::CarRed => [0xe6_9886, 0xd0_7467, 0xae_5a58, 0x8a_474e, 0x4a_2332],
            Self::CarBlue => [0x9d_bdda, 0x79_9dc2, 0x5f_82a7, 0x4b_698b, 0x28_3a55],
            Self::TailLight => [0xff_b0a0, 0xff_7a68, 0xe0_5050, 0xb0_3c48, 0x60_2030],
            Self::Concrete => [0xe9_e9ec, 0xd5_d6db, 0xc3_c5cd, 0xa9_acb9, 0x5b_6073],
            Self::Chalk => [0xff_ffff, 0xf3_f3f4, 0xdc_dde5, 0xbd_c1cf, 0x5c_6078],
            Self::Ebony => [0x75_7a8e, 0x4b_4f61, 0x39_3c4d, 0x2a_2c3b, 0x1a_1a27],
            Self::Lime => [0xe8_f58c, 0xc0_dd4c, 0x98_ba3c, 0x70_9135, 0x36_4c22],
            Self::Birch => [0xfd_e8c6, 0xf2_d3a5, 0xde_b782, 0xbf_9464, 0x6e_4d3d],
            Self::Tangerine => [0xff_c680, 0xff_9c42, 0xe0_7730, 0xb4_562c, 0x5c_2a1d],
            Self::Slate => [0xa9_b8cd, 0x92_a3bc, 0x80_92ad, 0x6d_7f9b, 0x3b_4862],
            Self::Navy => [0x62_7fb0, 0x43_5f94, 0x34_4c7b, 0x28_3b61, 0x16_203c],
            Self::Graphite => [0x86_8da0, 0x5a_6072, 0x45_4a5b, 0x34_3848, 0x1c_1e2b],
            Self::Fog => [0xee_f2f6, 0xd8_dfe8, 0xbd_c7d4, 0x9d_a9ba, 0x4c_576d],
            Self::Espresso => [0x9d_6f55, 0x74_4c3d, 0x5b_3a31, 0x45_2b27, 0x28_1819],
            Self::Abyss => [0x64_5d94, 0x48_4274, 0x39_3460, 0x2c_284d, 0x16_132c],
            Self::Dusk => [0x8f_89ba, 0x77_71a3, 0x68_6293, 0x57_5181, 0x2d_2850],
            Self::Foam => [0x57_5284, 0x3d_3862, 0x2f_2b4f, 0x23_203e, 0x12_0f23],
            Self::Pearl => [0xff_ffff, 0xed_e9f8, 0xcd_c6e4, 0xa6_9ec7, 0x49_4070],
            Self::Cyan => [0xdc_fdff, 0x74_f3f5, 0x2b_d0e4, 0x1c_9bbf, 0x13_4a6b],
            Self::Magenta => [0xff_e2f7, 0xff_84d3, 0xf2_43b0, 0xbb_2d91, 0x57_174c],
            Self::Plastic => [0xfd_f5ea, 0xe6_dbd6, 0xc4_b6ba, 0x9c_8e9b, 0x4c_4159],
            Self::Pane => [0xe8_f7ff, 0xbf_e4f2, 0xbf_e4f2, 0xbf_e4f2, 0xbf_e4f2],
            Self::Smoke => [0xd6_e6f5, 0x7d_9dbb, 0x5e_7a99, 0x5e_7a99, 0x5e_7a99],
            Self::CyanLight => [0x4f_e9ff; 5],
            Self::MagentaLight => [0xff_4fc0; 5],
            Self::CoolLight => [0xd8_ecff; 5],
            Self::SunPatch => [0xff_fbe4; 5],
            Self::Shadow => [0x3a_2038; 5],
            Self::Glass => [0xff_ffff; 5],
            Self::Halo => [0xff_c86e; 5],
            Self::ScreenLight => [0xa5_ecff; 5],
        }
    }

    fn opacity(self, tone: Tone) -> u8 {
        let steps = match self {
            Self::Shadow => [30, 50, 75, 95, 120],
            Self::Pane => [120, 74, 54, 40, 26],
            Self::Smoke => [130, 104, 84, 60, 40],
            Self::CyanLight | Self::MagentaLight => [120, 80, 52, 32, 17],
            Self::CoolLight => [120, 84, 56, 36, 18],
            Self::SunPatch => [120, 88, 60, 40, 20],
            Self::Glass => [110, 70, 40, 25, 15],
            Self::Halo => [120, 88, 62, 40, 20],
            Self::ScreenLight => [150, 110, 70, 40, 20],
            _ => return u8::MAX,
        };
        steps[tone as usize]
    }
}

impl Ink {
    pub(super) fn darker(self) -> Self {
        self.material.with(self.tone.darker())
    }

    pub(super) fn is_solid(self) -> bool {
        self.material.opacity(self.tone) == u8::MAX
    }

    pub(super) fn rgba(self) -> [u8; 4] {
        let [_, red, green, blue] = self.material.ramp()[self.tone as usize].to_be_bytes();
        [red, green, blue, self.material.opacity(self.tone)]
    }

    pub(super) fn distance_to(self, other: Self) -> i32 {
        let (one, other) = (self.rgba(), other.rgba());
        (0..3)
            .map(|index| (i32::from(one[index]) - i32::from(other[index])).pow(2))
            .sum::<i32>()
            .isqrt()
    }

    /// From 0 to 255, as the eye sees it: green counts the most.
    pub(super) fn light_to_the_eye(self) -> i32 {
        let [red, green, blue, _] = self.rgba().map(i32::from);
        (red * 3 + green * 6 + blue) / 10
    }
}
