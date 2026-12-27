//! The pieces of a person as letters. Each letter is a part of the look: `s` skin, `h` hair, `t` the top, `u` what is
//! under it, `a` an accent, `p` pants, `f` shoes, `e` eyes, `b` the cheeks, `m` the mouth, `g` glasses, `w` white,
//! `c` a mug, `y` and `k` confetti, `d` a drop of water, `o` steam. A capital letter is a fold: the same, but darker.

use super::stances::Mood;

/// From where a person is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    /// Who looks to the lower right.
    Front,
    /// Who looks to the upper left.
    Back,
}

pub(super) type Rows = &'static [&'static str];
/// Rows, and where they start from the middle of the person.
pub(super) type Placed = (Rows, i32, i32);

impl View {
    pub(super) fn head(self) -> Rows {
        match self {
            Self::Front => HEAD_FRONT,
            Self::Back => HEAD_BACK,
        }
    }

    /// And how much it starts before the leg.
    pub(super) fn shoe(self) -> (Rows, i32) {
        match self {
            Self::Front => (&["ffff..", "ffffff", "ffffff"], 0),
            Self::Back => (&["..ffff", "ffffff", ".fffff"], -2),
        }
    }

    pub(super) fn beard(self, mood: Mood) -> Placed {
        match self {
            Self::Front if mood.has_low_eyes() => BEARD_BELOW_LOW_EYES,
            Self::Front => BEARD_FRONT,
            Self::Back => BEARD_BACK,
        }
    }
}

/// The face comes from the [`Mood`].
const HEAD_FRONT: Rows = &[
    "..ssssssss..",
    ".ssssssssss.",
    "ssssssssssss",
    "ssssssssssss",
    "ssssssssssss",
    "ssssssssssss",
    "sSssssssssss",
    "sSssssssssss",
    "ssssssssssss",
    ".sssssssssss",
    "...sssssss..",
];

const HEAD_BACK: Rows = &[
    "..ssssssss..",
    ".ssssssssss.",
    "ssssssssssss",
    "ssssssssssss",
    "ssssssssssss",
    "ssssssssssss",
    "ssssssssssss",
    "bsssssssssss",
    "ssssssssssss",
    ".ssssssssss.",
    "...ssssss...",
];

pub(super) const EAR: Placed = (&["ss", "sS", "ss"], -3, -29);

pub(super) const TORSO: Rows = &[
    "...tttt...",
    ".tttttttt.",
    "tttttttttt",
    "tttttttttt",
    "tttttttttt",
    "tttttttttt",
    "tttttttttt",
    "tttttttttt",
    "tttttttttt",
    "tttttttttt",
    "pppppppppp",
    ".pppppppp.",
];

/// Who sleeps on the desk, from the shoulders at the left to the chair at the right.
pub(super) const BENT_BACK: Rows = &[
    ".....ttttt......",
    "...tttttttttt...",
    "..ttttttttttttt.",
    ".ttttttttttttttt",
    "tttttttttttttttt",
    "tttttttttttttttt",
    ".ttttttttttttttt",
    "...ttttttttttttt",
    ".....ttttttttttt",
    "......TTTTTTTTTT",
    ".......ppppppppp",
    "........ppppppp.",
];

impl Mood {
    /// One row lower than usual, where the moustache would be.
    fn has_low_eyes(self) -> bool {
        matches!(self, Self::Worried | Self::Focused | Self::Asleep)
    }

    /// It starts at the row of the eyes.
    pub(super) fn face(self) -> Rows {
        match self {
            Self::Calm => &[
                ".....we..we.",
                ".....we..we.",
                "....b.....b.",
                ".......mm...",
            ],
            Self::Happy => &[
                ".....we..we.",
                ".....we..we.",
                "...bb.m..mbb",
                ".......mm...",
            ],
            Self::Worried => &[
                "....e......e",
                ".....we..we.",
                ".....we..we.",
                ".......mm...",
                "......m..m..",
            ],
            Self::Focused => &[
                "............",
                ".....SS..SS.",
                ".....ee..ee.",
                ".......mm...",
            ],
            Self::Asleep => &[
                "............",
                "....e..ee..e",
                ".....ee..ee.",
                "....bb....bb",
                ".......m....",
            ],
        }
    }

    /// It starts two rows over the eyes. Who sleeps took the glasses off.
    pub(super) fn glasses(self) -> Rows {
        match self {
            Self::Calm | Self::Happy => &[
                "............",
                "gggg..gg..gg",
                "....g..gg..g",
                ".....gg..gg.",
            ],
            Self::Worried | Self::Focused => &[
                "............",
                "............",
                "gggg..gg..gg",
                "....g..gg..g",
                ".....gg..gg.",
            ],
            Self::Asleep => &[],
        }
    }
}

const BEARD_FRONT: Placed = (
    &[
        ".h..........",
        ".hh.........",
        ".hhh..hhhh.h",
        ".hhhhhhMMhhh",
        ".hhhhhhhhhhh",
        "...hhhhhhh..",
    ],
    -6,
    -29,
);
const BEARD_BELOW_LOW_EYES: Placed = (
    &[
        ".h..........",
        ".hh.........",
        ".hh........h",
        ".hhhhhhMMhhh",
        ".hhhhhhhhhhh",
        "...hhhhhhh..",
    ],
    -6,
    -29,
);
const BEARD_BACK: Placed = (&["h..", "hh.", "hhh", ".hh"], -6, -27);

pub(super) const OPEN_HAND: Rows = &["s.s.s", "s.s.s", "sssss", ".sss."];

pub(super) const SHEET: [&str; 11] = [
    "wwwwwwwww",
    "wwwwwwwww",
    "wWWWWWwww",
    "wwwwwwwww",
    "wWWWWWWWw",
    "wwwwwwwww",
    "wWWWWWwww",
    "wwwwwwwww",
    "wWWWWWWWw",
    "wwwwwwwww",
    "wwwwwwwww",
];

pub(super) const MUG: Rows = &[
    "CCCCCC..", "cccccccc", "cccccc.c", "cccccc.c", "cccccccc", "cccccc..", ".cccc...",
];
pub(super) const STEAM: [Rows; 2] = [
    &["..o....", ".o...o.", ".o..o..", "..o.o..", "..o..o."],
    &[".o.....", "..o.o..", "..o..o.", ".o...o.", ".o..o.."],
];

pub(super) const SWEAT: [&str; 4] = [".d", ".d", "dd", "dd"];

/// It falls from one picture to the other.
pub(super) const CONFETTI: [[&str; 22]; 2] = [
    [
        "......................................",
        "..............aa......................",
        ".......................k..............",
        "....yy.................kk........yy...",
        "....y.................................",
        ".........k.........yy.................",
        ".........kk........y........aa........",
        "......................................",
        ".k....................................",
        ".kk.................................kk",
        "....................................k.",
        "...aa.................................",
        "..................................y...",
        "..................................yy..",
        ".yy...................................",
        ".y..................................aa",
        "......................................",
        "...k..................................",
        "...kk.............................kk..",
        "..................................k...",
        "......................................",
        "......................................",
    ],
    [
        "......................................",
        "......................................",
        "......yy..............................",
        "................................a.....",
        "................................aa....",
        "...................................yy.",
        "..kk...............................y..",
        "......................................",
        "....................................k.",
        ".aa.................................kk",
        ".a....................................",
        "...................................aa.",
        "...y..................................",
        "...yy.................................",
        "..................................kk..",
        ".kk...............................k...",
        "......................................",
        "...................................y..",
        "....aa.............................yy.",
        "....a.................................",
        ".................................kk...",
        "...y..................................",
    ],
];

pub(super) const TOUSLED_FRONT: Placed = (
    &[
        ".....hhh.hh...",
        "...hhhhhhhhh..",
        "..hhhhhhhhhhh.",
        ".hhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhH.hhH.hh",
        "hhhhhh........",
        "hhhhh.........",
        "hhhh..........",
        ".hh...........",
        ".hh...........",
    ],
    -7,
    -38,
);

pub(super) const TOUSLED_BACK: Placed = (
    &[
        "...hh.hhh.....",
        "..hhhhhhhhh...",
        ".hhhhhhhhhhh..",
        "hhhhhhhhhhhhh.",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        ".hhhhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        "...hhhhhhhhhhh",
        "....hhhhhhhhhh",
        ".....hhhhhhhhh",
        "......hhHhhHh.",
        ".......h.hh...",
    ],
    -7,
    -38,
);

pub(super) const LONG_FRONT: Placed = (
    &[
        "....hhhhhhh...",
        "..hhhhhhhhhhh.",
        ".hhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhHhhhh",
        "hhhhhhhhH.hhhh",
        "hhhhhhH....hhh",
        "hhhhh.......hh",
        "hhhh.........h",
        "hhhh.........h",
        "hhhh.........h",
        "hhhh.........h",
        "hhhhh.........",
        "hhhhh.........",
        "hhhhh.........",
        ".hhhh.........",
        "..hh..........",
    ],
    -7,
    -37,
);

pub(super) const LONG_BACK: Placed = (
    &[
        "...hhhhhhh....",
        ".hhhhhhhhhhh..",
        "hhhhhhhhhhhhh.",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        ".hhhhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        "...hhhhhhhhhhh",
        "...hhhhhhhhhhh",
        "...hhhhhhhhhhh",
        "...hhhhhhhhhhh",
        "....hhhhhhhhh.",
        ".....hhhhhhh..",
    ],
    -7,
    -37,
);

pub(super) const CURLS_FRONT: Placed = (
    &[
        ".....hhh.hhh....",
        "...hhhhhhhhhhh..",
        "..hhhHhhhHhhhhh.",
        ".hhhhhhhhhhhHhh.",
        "hhhHhhhHhhhhhhhh",
        "hhhhhhhhhhHhhhhh",
        ".hhhhhHhhhhhhHhh",
        "hhhHhhhh.hhh.hhh",
        "hhhhhh.........h",
        "hhHhh...........",
        "hhhhh...........",
        ".hHhh...........",
        ".hhh............",
    ],
    -8,
    -39,
);

pub(super) const CURLS_BACK: Placed = (
    &[
        "....hhh.hhh.....",
        "..hhhhhhhhhhh...",
        ".hhhhHhhhHhhhh..",
        ".hhHhhhhhhhhhhh.",
        "hhhhhhhhHhhhHhhh",
        "hhhhHhhhhhhhhhhh",
        "hhhhhhhhhHhhhhh.",
        ".hhhhhhHhhhhHhhh",
        "...hhhhhhhhhhhhh",
        "....hhhhhHhhhHh.",
        ".....hhhhhhhhhhh",
        ".....hhHhhhHhhh.",
        "......hhhhhhhh..",
        ".......hh.hh....",
    ],
    -8,
    -39,
);

pub(super) const BUN_FRONT: Placed = (
    &[
        "....hhhh......",
        "...hhhhhh.....",
        "...hhhhhh.....",
        "....HHHHhhh...",
        "..hhhhhhhhhhh.",
        ".hhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhHHhhh",
        "hhhhhhhH...hhh",
        "hhhhhh.......h",
        "hhhh..........",
        "hhh...........",
        ".hh...........",
    ],
    -7,
    -40,
);

pub(super) const BUN_BACK: Placed = (
    &[
        "......hhhh....",
        ".....hhhhhh...",
        ".....hhhhhh...",
        "...hhhHHHH....",
        ".hhhhhhhhhhh..",
        "hhhhhhhhhhhhh.",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        ".hhhhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        "....hhhhhhhhhh",
        ".....hhhhhhhh.",
        ".......hhhhh..",
    ],
    -7,
    -40,
);

/// Close to the head.
pub(super) const CROPPED_FRONT: Placed = (
    &[
        "....hhhhhh....",
        "..hhhhhhhhhh..",
        ".hhhhhhhhhhhh.",
        ".hhhhhhhhhhhh.",
        ".hhhhhh...hhh.",
        ".hhhh.......h.",
        ".hhh..........",
        ".hH...........",
    ],
    -7,
    -36,
);

pub(super) const CROPPED_BACK: Placed = (
    &[
        "....hhhhhh....",
        "..hhhhhhhhhh..",
        ".hhhhhhhhhhhh.",
        ".hhhhhhhhhhhh.",
        ".hhhhhhhhhhhh.",
        "..hhhhhhhhhhh.",
        "...hhhhhhhhhh.",
        "....hhhhhhhhh.",
        ".....HhhhhhhH.",
        "......HHHHHH..",
    ],
    -7,
    -36,
);

pub(super) const PONYTAIL_FRONT: Placed = (
    &[
        ".......hhhhhh....",
        ".....hhhhhhhhhh..",
        "....hhhhhhhhhhhh.",
        "..hhhhhhhhhhhhhhh",
        ".hhHhhhhhhhhhhhhh",
        "hhhHhhhhhh...hhhh",
        "hhhHhhhh.......hh",
        "hhh.hhh..........",
        "hhh..hh..........",
        "hhh..hh..........",
        ".hh..............",
        ".hh..............",
        "..h..............",
    ],
    -10,
    -37,
);

pub(super) const PONYTAIL_BACK: Placed = (
    &[
        "....hhhhhh......",
        "..hhhhhhhhhh....",
        ".hhhhhhhhhhhh...",
        "hhhhhhhhhhhhhh..",
        "hhhhhhhhhaahhhh.",
        "hhhhhhhhHhhhhhhh",
        "hhhhhhhhHhhhhhhh",
        ".hhhhhhhHhhhhhhh",
        "..hhhhhhHhhhhhhh",
        "....hhhhHhhhhhhh",
        ".....hhhHhhhhhh.",
        "......hh.Hhhhhh.",
        ".........Hhhhhh.",
        ".........Hhhhh..",
        "..........hhhh..",
        "...........hh...",
    ],
    -7,
    -37,
);

/// A scarf around the head and the neck, in the color of the accent.
pub(super) const SCARF_FRONT: Placed = (
    &[
        "....aaaaaa....",
        "..aaaaaaaaaa..",
        ".aaaaaaaaaaaa.",
        "aaaaaaaaaaaaaa",
        "aaaaaaaAAAAaaa",
        "aaaaaA......aa",
        "aaaaA........a",
        "aaaaA........a",
        "aaaaA........a",
        "aaaaA........a",
        "aaaaA........a",
        "aaaaaA......aa",
        "aaaaaaA....aa.",
        ".aaaaaaAAAAaa.",
        "..aaaaaaaaaa..",
        "..aaaaaaAaaa..",
        "...aaAAAaaa...",
        "....aaaaa.....",
    ],
    -7,
    -37,
);

pub(super) const SCARF_BACK: Placed = (
    &[
        "....aaaaaa....",
        "..aaaaaaaaaa..",
        ".aaaaaaaaaaaa.",
        "aaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaa",
        ".aaaaaaaaaaaaa",
        ".aaaaaaaaaaaaa",
        ".aaaaaaaaaaaaa",
        ".aaaaaaaaaaaaa",
        "..aaaaaaaaaaaa",
        "..aaAaaaaaaaaa",
        "..aaaAAaaaaaa.",
        ".aaaaaaAAAaaaa",
        ".aaaaaaaaaaaaa",
        "..aaaaaaaaaaa.",
        "....aaaaaaa...",
    ],
    -7,
    -37,
);

pub(super) const BOB_FRONT: Placed = (
    &[
        "....hhhhhhh...",
        "..hhhhhhhhhhh.",
        ".hhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhHhhhHhhh",
        "hhhhh.......hh",
        "hhhhh........h",
        "hhhhh........h",
        "hhhhh........h",
        "hhhhh........h",
        "hhhhhh.......h",
        ".hhhhh........",
    ],
    -7,
    -37,
);

pub(super) const BOB_BACK: Placed = (
    &[
        "...hhhhhhh....",
        ".hhhhhhhhhhh..",
        "hhhhhhhhhhhhh.",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        "hhhhhhhhhhhhhh",
        ".hhhhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        "...hhhhhhhhhhh",
        "...hhhhhhhhhh.",
    ],
    -7,
    -37,
);

/// Combed up at the front, and short at the sides.
pub(super) const QUIFF_FRONT: Placed = (
    &[
        ".......hhhhh..",
        ".....hhhhhhhh.",
        "...hhhhhhhhhhh",
        "..hhhhhhhhhhhh",
        ".hhhhhhhhhhhhh",
        ".hhhhhhhhhhhh.",
        ".hhhhhhhhHHH..",
        ".hhhhhH.......",
        ".hhhh.........",
        ".hhh..........",
        ".hH...........",
    ],
    -7,
    -39,
);

pub(super) const QUIFF_BACK: Placed = (
    &[
        "..hhhhh.......",
        ".hhhhhhhh.....",
        "hhhhhhhhhhh...",
        "hhhhhhhhhhhh..",
        "hhhhhhhhhhhhh.",
        ".hhhhhhhhhhhh.",
        ".hhhhhhhhhhhh.",
        "..hhhhhhhhhhh.",
        "...hhhhhhhhhh.",
        "....hhhhhhhhh.",
        ".....HhhhhhhH.",
        "......HHHHHH..",
    ],
    -7,
    -39,
);

/// A jacket over a shirt, with a tie.
pub(super) const BLAZER_FRONT: Rows = &[
    "....wwww..",
    "...TwaawT.",
    ".yyTwaawT.",
    "....TaaT..",
    ".....TT...",
    ".....T....",
    ".....T....",
    "..TT.T....",
    ".....T....",
    ".....T....",
];
pub(super) const BLAZER_BACK: Rows = &[
    "...wwww...",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    ".....T....",
    ".....T....",
    ".....T....",
    ".....T....",
];

/// A hood around the neck, two cords and a pocket.
pub(super) const HOODIE_FRONT: Rows = &[
    "..TTTTTTT.",
    ".TTtuutTT.",
    "....w..w..",
    "....w..w..",
    ".......w..",
    "..........",
    "...TTTTTT.",
    "..T......T",
    "..T......T",
    "..TTTTTTTT",
];
pub(super) const HOODIE_BACK: Rows = &[
    "..tttttt..",
    ".tttttttt.",
    ".TttttttT.",
    "..TttttT..",
    "...TTTT...",
    "..........",
    "..........",
    "..........",
    "..........",
    "TTTTTTTTTT",
];

/// Open over a striped shirt.
pub(super) const CARDIGAN_FRONT: Rows = &[
    "...uuuu...",
    "...TuuuuT.",
    "...TaaaaT.",
    "...TuuuuT.",
    "...TaaaaT.",
    "...TuuuuT.",
    "...TaaaaT.",
    "...TuuuuT.",
    "...TaaaaT.",
    "...TuuuuT.",
];
pub(super) const CARDIGAN_BACK: Rows = &[
    "...uuuu...",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "TTTTTTTTTT",
    "..........",
];
