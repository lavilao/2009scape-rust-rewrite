//! Revision 530 character design choices and recolors.
//!
//! Style ordering: 2009scape's Tutorial Island `CharacterDesign.java` and
//! `Gender.java`. Palette entries: rt4-client's `PlayerAppearance.java` (game 0).

/// Identity-kit choices in head, jaw, torso, arms, wrists, legs, feet order.
pub const LOOKS: [[&[u16]; 7]; 2] = [
    [
        &[
            0, 1, 2, 3, 4, 5, 6, 7, 8, 91, 92, 93, 94, 95, 96, 97, 261, 262, 263, 264, 265, 266,
            267, 268,
        ],
        &[
            10, 11, 12, 13, 14, 15, 16, 17, 98, 99, 100, 101, 102, 103, 104, 305, 306, 307, 308,
        ],
        &[18, 19, 20, 21, 22, 23, 24, 25, 111, 112, 113, 114, 115, 116],
        &[26, 27, 28, 29, 30, 31, 105, 106, 107, 108, 109, 110],
        &[33, 34, 84, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126],
        &[36, 37, 38, 39, 40, 85, 86, 87, 88, 89, 90],
        &[42, 43],
    ],
    [
        &[
            45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 135, 136, 137, 138, 139, 140, 141, 142, 143,
            144, 145, 146, 269, 270, 271, 272, 273, 274, 275, 276, 277, 278, 279, 280,
        ],
        &[1000],
        &[56, 57, 58, 59, 60, 153, 154, 155, 156, 157, 158],
        &[61, 62, 63, 64, 65, 147, 148, 149, 150, 151, 152],
        &[
            68, 67, 127, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168,
        ],
        &[
            70, 71, 72, 73, 74, 75, 76, 77, 128, 129, 130, 131, 132, 133, 134,
        ],
        &[79, 80],
    ],
];

/// Color ids, in the order used by the designer swatches.
pub const COLORS: [&[u8]; 5] = [
    &[
        20, 19, 10, 18, 4, 5, 15, 7, 0, 6, 21, 9, 22, 17, 8, 16, 11, 24, 23, 3, 2, 1, 14, 13, 12,
    ],
    &[
        24, 23, 2, 22, 12, 11, 6, 19, 4, 0, 9, 13, 25, 8, 15, 26, 21, 7, 20, 14, 10, 28, 27, 3, 5,
        18, 17, 1, 16,
    ],
    &[
        26, 24, 23, 3, 22, 13, 12, 7, 19, 5, 1, 10, 14, 25, 9, 0, 21, 8, 20, 15, 11, 28, 27, 4, 6,
        18, 17, 2, 16,
    ],
    &[0, 1, 2, 3, 4, 5],
    &[7, 6, 5, 4, 3, 2, 1, 0],
];

const SOURCE_BODY_COLORS: [u16; 5] = [6798, 8741, 25238, 4626, 4550];
const SOURCE_SKIN_COLORS: [u16; 5] = [55232, 9104, 65535, 65535, 65535];
const DESTINATION_BODY_COLORS: [&[u16]; 5] = [
    &[
        6798, 107, 10283, 16, 4797, 7744, 5799, 4634, 33697, 22433, 2983, 54193, 8, 5281, 10438,
        3650, 38214, 43691, 200, 571, 908, 21830, 28946, 49835, 51526,
    ],
    &[
        8741, 12, 64030, 43162, 7735, 8404, 1701, 38430, 24094, 10153, 56621, 4783, 1341, 16578,
        35003, 25239, 8, 5281, 10438, 3650, 38214, 43691, 200, 571, 908, 21830, 28946, 49835,
        51526,
    ],
    &[
        25238, 8742, 12, 64030, 43162, 7735, 8404, 1701, 38430, 24094, 10153, 56621, 4783, 1341,
        16578, 35003, 8, 5281, 10438, 3650, 38214, 43691, 200, 571, 908, 21830, 28946, 49835,
        51526,
    ],
    &[4626, 11146, 6439, 12, 4758, 10270],
    &[4550, 4537, 5681, 5673, 5790, 6806, 8076, 4574],
];
const DESTINATION_SKIN_COLORS: [&[u16]; 5] = [
    &[
        6554, 115, 10304, 28, 5702, 7756, 5681, 4510, 33701, 22437, 2859, 54197, 16, 5157, 10446,
        3658, 38222, 43571, 472, 580, 784, 21966, 28950, 49839, 51534,
    ],
    &[
        9104, 10275, 7595, 3610, 7975, 8526, 918, 38802, 24466, 10145, 58654, 5027, 1457, 16565,
        34991, 25486, 24, 5392, 10429, 3673, 38201, 43579, 192, 687, 412, 21821, 28835, 50076,
        51517,
    ],
    &[],
    &[],
    &[],
];

/// An appearance payload saved by the native first-login flow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CharacterDesign {
    pub one_button: bool,
    pub gender: u8,
    pub styles: [u8; 7],
    pub colors: [u8; 5],
}

impl CharacterDesign {
    pub fn valid(self) -> bool {
        LOOKS.get(usize::from(self.gender)).is_some_and(|parts| {
            self.styles
                .iter()
                .zip(parts)
                .all(|(&idx, kits)| usize::from(idx) < kits.len())
        }) && self
            .colors
            .iter()
            .zip(COLORS)
            .all(|(color, choices)| choices.contains(color))
    }

    pub fn kit(self, part: usize) -> u16 {
        LOOKS[usize::from(self.gender)][part][usize::from(self.styles[part])]
    }

    pub fn cycle(&mut self, part: usize, delta: i16) {
        let len = LOOKS[usize::from(self.gender)][part].len() as i16;
        self.styles[part] = (i16::from(self.styles[part]) + delta).rem_euclid(len) as u8;
    }

    pub fn recolors(self) -> impl Iterator<Item = (u16, u16)> {
        let colors = self.colors.map(usize::from);
        [
            (SOURCE_BODY_COLORS, DESTINATION_BODY_COLORS),
            (SOURCE_SKIN_COLORS, DESTINATION_SKIN_COLORS),
        ]
        .into_iter()
        .flat_map(move |(source, palette)| {
            colors
                .into_iter()
                .enumerate()
                .filter_map(move |(part, id)| {
                    palette[part].get(id).map(|&value| (source[part], value))
                })
        })
    }
}

pub fn swatch(part: usize, id: u8) -> u16 {
    DESTINATION_BODY_COLORS[part][usize::from(id)]
}
