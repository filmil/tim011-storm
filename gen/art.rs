// SPDX-License-Identifier: Apache-2.0

//! Every picture of the game, drawn as text.
//!
//! In tiles a character is one pixel: ` ` is black, `.` dim, `+` middle and
//! `#` bright. Sprites use the same levels, and ` ` is transparent there;
//! `o` is an opaque black pixel.

/// Tile kinds. The four bits of a tile in a template.
pub mod tile {
    pub const AIR: u8 = 0;
    pub const WALL: u8 = 1;
    pub const ROCK: u8 = 2;
    pub const PLAT: u8 = 3;
    pub const LADDER: u8 = 4;
    pub const SPIKES: u8 = 5;
    pub const WATER: u8 = 6;
    pub const BREAK: u8 = 7;
    pub const GATE: u8 = 8;
    pub const HAZARD: u8 = 9;
    pub const DECOR1: u8 = 10;
    pub const DECOR2: u8 = 11;
    pub const CRUMBLE: u8 = 12;
    pub const ROPE: u8 = 13;
    pub const ALTAR: u8 = 14;
    pub const GRASS: u8 = 15;

    /// The names, for the C header.
    pub const NAMES: [&str; 16] = [
        "AIR", "WALL", "ROCK", "PLAT", "LADDER", "SPIKES", "WATER", "BREAK", "GATE", "HAZARD",
        "DECOR1", "DECOR2", "CRUMBLE", "ROPE", "ALTAR", "GRASS",
    ];

    /// Whether the hero cannot pass through a tile.
    pub fn solid(t: u8) -> bool {
        matches!(t, WALL | ROCK | BREAK | GATE | CRUMBLE | ALTAR | GRASS)
    }

    /// Whether a tile can be climbed.
    pub fn climb(t: u8) -> bool {
        matches!(t, LADDER | ROPE)
    }

    /// Whether a tile hurts.
    pub fn hurts(t: u8) -> bool {
        matches!(t, SPIKES | HAZARD)
    }
}

/// The number of themes: ruins, catacombs, cisterns and mines.
pub const THEMES: usize = 4;

type Tile = [&'static str; 8];

/// The walls, one for each theme.
const WALLS: [Tile; THEMES] = [
    // Ruins: large bricks.
    [
        "###+.###", "#++.+.++", "+++...++", "........", "+.###+##", "..#++.++", "..+++.++",
        "........",
    ],
    // Catacombs: rough blocks.
    [
        "+##+.+#+", "#+.+.#++", "+..+.+.+", "....  ..", ".+#+#+..", "+#+..++.", "++.  .+.",
        "..  ....",
    ],
    // Cisterns: smooth wet blocks.
    [
        "++++.+++", "+..+.+..", "+..+.+..", "....#...", "+.++++.+", "..+..+.+", "#.+..+..",
        "........",
    ],
    // Mines: broken rock.
    [
        "+.++ .+#", ".+#+. ++", " .++.+. ", "+.. .+..", "++. .++ ", "#+.+. .+", ".+.++.+.",
        " .  .. .",
    ],
];

const ROCKS: [Tile; THEMES] = [
    [
        "        ", "     .  ", "        ", "        ", "        ", " .      ", "        ",
        "        ",
    ],
    [
        "        ", "   .    ", "        ", "        ", "        ", "       .", "        ",
        "        ",
    ],
    [
        "        ", "  .     ", "        ", "        ", "        ", "      . ", "        ",
        "        ",
    ],
    [
        "        ", "      . ", "        ", "        ", "  .     ", "        ", "        ",
        "        ",
    ],
];

/// The top edge of solid rock under open air, one for each theme: two rows
/// over the body.
const EDGES: [[&str; 2]; THEMES] = [
    ["#+##+#+#", "+.+..+.+"],
    ["#+#+##+#", ".+..+.+."],
    ["########", "+.+.+.+."],
    ["##+#+###", "+. .+..+"],
];

/// The back wall, shown in lit air only.
const BACK: Tile = [
    "        ", "        ", "      . ", "        ", "        ", "        ", "        ", "        ",
];

const PLATS: [Tile; THEMES] = [
    // A stone slab.
    [
        "#+#+##+#", ".+..+.+.", "  .   . ", "        ", "        ", "        ", "        ",
        "        ",
    ],
    // Planks.
    [
        "+#+##+#+", "+ .  . +", "        ", "        ", "        ", "        ", "        ",
        "        ",
    ],
    // An iron grate.
    [
        "########", "+ + + + ", "        ", "        ", "        ", "        ", "        ",
        "        ",
    ],
    // A mine beam.
    [
        "##+#####", "+.+.+.+.", " +    + ", "        ", "        ", "        ", "        ",
        "        ",
    ],
];

const LADDER: Tile = [
    "+    +  ", "+####+  ", "+    +  ", "+    +  ", "+####+  ", "+    +  ", "+    +  ", "+####+  ",
];

const SPIKES: Tile = [
    "        ", "        ", "        ", "  #   # ", "  #   # ", " +#+ +#+", " +#+ +#+", "########",
];

const WATER: Tile = [
    "        ", " .. ..  ", ".  .  ..", "+.+.+.+.", ".+.+.+.+", "+.+.+.+.", ".+.+.+.+", "+.+.+.+.",
];

const BREAK: Tile = [
    "+#+.+##+", "#+..+.+#", "+..#...+", "..#.#...", ".#...#..", "+...+.#+", "#+.+..+#", "+#+.+#+.",
];

const GATE: Tile = [
    "#+#+#+#+", "# # # # ", "# # # # ", "#+#+#+#+", "# # # # ", "# # # # ", "#+#+#+#+", "# # # # ",
];

const HAZARDS: [Tile; THEMES] = [
    // Thorns.
    [
        "        ", "        ", "   .    ", " . +  . ", " +.+ .+ ", "+#+#+#+.", "#+#+#+#+",
        "+#+#+#+#",
    ],
    // Bones.
    [
        "        ", "        ", "        ", "        ", "  #   # ", " ##+ ##+", "#+.#+#.#",
        "+#+#+#+#",
    ],
    // Acid.
    [
        "        ", "        ", "   #    ", "        ", " #   #  ", "#+#+#+#+", "+#+#+#+#",
        "#+#+#+#+",
    ],
    // Embers.
    [
        "        ", "   +    ", "        ", "  + .+  ", " .++ #. ", "+##+###+", "#######+",
        "##+#####",
    ],
];

const DECOR1: [Tile; THEMES] = [
    // Ivy.
    [
        "  .+    ", "  +. .  ", "   .+.  ", "  .+    ", "  +.    ", "   +.   ", "   .    ",
        "        ",
    ],
    // A chain.
    [
        "   +    ", "  + +   ", "   +    ", "  + +   ", "   +    ", "  + +   ", "   +    ",
        "  + +   ",
    ],
    // Dripping water.
    [
        "  .  .  ", "  .     ", "     .  ", "  .     ", "        ", "     .  ", "        ",
        "  .     ",
    ],
    // A prop.
    [
        "   +#   ", "   +#   ", "   +#   ", "   +#   ", "   +#   ", "   +#   ", "   +#   ",
        "   +#   ",
    ],
];

const DECOR2: [Tile; THEMES] = [
    // A window slit.
    [
        "        ", "  ....  ", "  .  .  ", "  .  .  ", "  .  .  ", "  ....  ", "        ",
        "        ",
    ],
    // A skull in a niche.
    [
        "        ", " ...... ", " .+##+. ", " .# #+. ", " .+##+. ", " ..++.. ", " ...... ",
        "        ",
    ],
    // A grating.
    [
        "        ", " +.+.+. ", " .   .  ", " +   +  ", " .   .  ", " +.+.+. ", "        ",
        "        ",
    ],
    // A lantern hook.
    [
        "  ####  ", "   +    ", "   +    ", "  .#.   ", "  #+#   ", "  .#.   ", "        ",
        "        ",
    ],
];

const CRUMBLE: Tile = [
    "+#.+#+.#", "#. +. +.", ". .  . .", "        ", "        ", "        ", "        ", "        ",
];

const ROPE: Tile = [
    "   +.   ", "   .+   ", "   +.   ", "   .+   ", "   +.   ", "   .+   ", "   +.   ", "   .+   ",
];

const ALTAR: Tile = [
    "########", "#+.+.+.#", "+#+##+#+", " ++  ++ ", " +#  #+ ", " ++  ++ ", " +#  #+ ", "########",
];

const GRASS: [Tile; THEMES] = [
    [
        "+ .+ +. ", "#+#+##+#", "++.+++.+", "+.+..+.+", "..+.+...", "+...+.+.", ".+.+..+.",
        "+.+..+..",
    ],
    [
        "########", "++.+++.+", "+.+..+.+", "..+.+...", "+...+.+.", ".+.+..+.", "+.+..+..",
        "..+..+.+",
    ],
    [
        "########", "++.+++.+", "+.+..+.+", "..+.+...", "+...+.+.", ".+.+..+.", "+.+..+..",
        "..+..+.+",
    ],
    [
        "########", "++.+++.+", "+.+..+.+", "..+.+...", "+...+.+.", ".+.+..+.", "+.+..+..",
        "..+..+.+",
    ],
];

fn level(c: char) -> u8 {
    match c {
        ' ' | 'o' => 0,
        '.' => 1,
        '+' => 2,
        '#' => 3,
        _ => panic!("unknown pixel {c:?}"),
    }
}

/// The picture of one tile kind in one theme, as 8 rows of 8 levels.
/// `top` says that open air is above it: solid tiles then get a bright edge,
/// so a floor reads as a thin ledge and not as a block. Air is the faint
/// back wall, which only the torch shows.
pub fn tile_picture(kind: u8, theme: usize, top: bool) -> [[u8; 8]; 8] {
    let art = match kind {
        tile::AIR => BACK,
        tile::WALL => WALLS[theme],
        tile::ROCK => ROCKS[theme],
        tile::PLAT => PLATS[theme],
        tile::LADDER => LADDER,
        tile::SPIKES => SPIKES,
        tile::WATER => WATER,
        tile::BREAK => BREAK,
        tile::GATE => GATE,
        tile::HAZARD => HAZARDS[theme],
        tile::DECOR1 => DECOR1[theme],
        tile::DECOR2 => DECOR2[theme],
        tile::CRUMBLE => CRUMBLE,
        tile::ROPE => ROPE,
        tile::ALTAR => ALTAR,
        tile::GRASS => GRASS[theme],
        _ => unreachable!(),
    };
    let mut out = [[0; 8]; 8];
    for (r, row) in art.iter().enumerate() {
        assert_eq!(row.len(), 8, "tile {kind} theme {theme} row {r}");
        for (c, ch) in row.chars().enumerate() {
            out[r][c] = level(ch);
        }
    }
    let edged = matches!(
        kind,
        tile::WALL | tile::ROCK | tile::BREAK | tile::CRUMBLE | tile::GRASS
    );
    if top && edged {
        for (r, row) in EDGES[theme].iter().enumerate() {
            for (c, ch) in row.chars().enumerate() {
                out[r][c] = out[r][c].max(level(ch));
            }
        }
    }
    out
}

/// A sprite: rows of pixels, `None` where transparent.
#[derive(Clone)]
pub struct Sprite {
    pub name: String,
    pub rows: Vec<Vec<Option<u8>>>,
}

impl Sprite {
    fn parse(name: &str, art: &[&str]) -> Sprite {
        let width = art.iter().map(|r| r.len()).max().unwrap_or(0);
        let rows = art
            .iter()
            .map(|r| {
                let mut v: Vec<Option<u8>> = r
                    .chars()
                    .map(|c| if c == ' ' { None } else { Some(level(c)) })
                    .collect();
                v.resize(width, None);
                v
            })
            .collect();
        Sprite {
            name: name.to_string(),
            rows,
        }
    }

    /// The same sprite facing the other way.
    pub fn mirrored(&self, name: &str) -> Sprite {
        Sprite {
            name: name.to_string(),
            rows: self
                .rows
                .iter()
                .map(|r| r.iter().rev().copied().collect())
                .collect(),
        }
    }

    pub fn width(&self) -> usize {
        self.rows.first().map_or(0, |r| r.len())
    }

    pub fn height(&self) -> usize {
        self.rows.len()
    }
}

/// Sprites drawn facing right. The generator adds the left-facing copies.
const FACING: &[(&str, &[&str])] = &[
    // The hero: five pixels wide, eight rows high.
    (
        "HERO_STAND",
        &[
            " ++  ", " +#o ", "  #  ", " ### ", "# # #", " +++ ", " # # ", " # # ",
        ],
    ),
    (
        "HERO_WALK1",
        &[
            " ++  ", " +#o ", "  #  ", " ### ", "# # #", " +++ ", " # # ", "#   #",
        ],
    ),
    (
        "HERO_WALK2",
        &[
            " ++  ", " +#o ", "  #  ", " ### ", " ##  ", " +++ ", "  #  ", "  #  ",
        ],
    ),
    (
        "HERO_JUMP",
        &[
            " ++ #", " +#o#", "  ## ", "#### ", "  #  ", " +++ ", "#   #", "     ",
        ],
    ),
    (
        "HERO_ATTACK",
        &[
            " ++  ", " +#o ", "  #  ", " ####", " #   ", " +++ ", " # # ", "#   #",
        ],
    ),
    (
        "HERO_HURT",
        &[
            "  ++ ", " o#+ ", "  #  ", "#####", "  #  ", " +++ ", "#   #", "#   #",
        ],
    ),
    // A rat: smaller than the hero.
    ("RAT1", &["   .+# ", ".++++#o", " +++++#", "  # #  "]),
    ("RAT2", &["   .+# ", ".++++#o", " +++++#", " #   # "]),
    // A skeleton: the size of the hero.
    (
        "SKEL1",
        &[
            " ##  ", " #o# ", "  #  ", "#+#+#", "  #  ", " +.+ ", " + + ", " # # ",
        ],
    ),
    (
        "SKEL2",
        &[
            " ##  ", " #o# ", "  #  ", " +#+#", "  #  ", " +.+ ", " + + ", "#   #",
        ],
    ),
    // A hooded archer: the size of the hero.
    (
        "ARCHER",
        &[
            " ... ", ".o#. ", " ... ", ".+++#", ".+++#", " +++#", " + + ", " + + ",
        ],
    ),
    // A slime.
    (
        "SLIME1",
        &[
            "        ", "  ++++  ", " +#o#o+ ", "++++++++", "+.+.+.++", " ++++++ ",
        ],
    ),
    (
        "SLIME2",
        &[
            "  ++++  ", " +#o#o+ ", " ++++++ ", " ++++++ ", "+.+.+.++", "++++++++",
        ],
    ),
    // A ghoul: one and a half times the hero.
    (
        "GHOUL1",
        &[
            "  +++   ", " +#o#+  ", " +###+  ", "  +.+   ", " +++++  ", "++++++# ", "# +++ # ",
            "  +++   ", "  + +   ", " ++ ++  ", " +   +  ", "##   ## ",
        ],
    ),
    (
        "GHOUL2",
        &[
            "  +++   ", " +#o#+  ", " +###+  ", "  +.+   ", " +++++# ", "++++++  ", "# +++   ",
            "  +++   ", "  + +   ", "  + +   ", "  + +   ", " ## ##  ",
        ],
    ),
    // A troll: twice the hero and more.
    (
        "TROLL",
        &[
            "    ++++    ",
            "   +#oo#+   ",
            "   +####+   ",
            "   ++..++   ",
            "  ++++++++  ",
            " ++++++++++ ",
            "+++ ++++ +++",
            "#+  ++++  +#",
            "##  ++++  ##",
            "#   ++++   #",
            "    ++++    ",
            "   ++++++   ",
            "   ++  ++   ",
            "   ++  ++   ",
            "   ++  ++   ",
            "   ++  ++   ",
            "  ###  ###  ",
            "  ###  ###  ",
        ],
    ),
    // A stone golem: three times the hero.
    (
        "GOLEM",
        &[
            "     ######     ",
            "    #+o++o+#    ",
            "    #++++++#    ",
            "    #+....+#    ",
            "     ######     ",
            "  ############  ",
            " #++++####++++# ",
            "#+++ +####+ +++#",
            "#++  +####+  ++#",
            "#++  +####+  ++#",
            "###  +####+  ###",
            "###  +####+  ###",
            "     +####+     ",
            "     ######     ",
            "    ###  ###    ",
            "    #++  ++#    ",
            "    #++  ++#    ",
            "    #++  ++#    ",
            "    #++  ++#    ",
            "    #++  ++#    ",
            "    #++  ++#    ",
            "   ####  ####   ",
            "   ####  ####   ",
            "   ####  ####   ",
        ],
    ),
    // The ogre guardian: four times as wide and as high as the hero.
    (
        "OGRE",
        &[
            "       ######       ",
            "      #++++++#      ",
            "     #+#o++o#+#     ",
            "     #++++++++#     ",
            "     #+.#..#.+#     ",
            "      #+....+#      ",
            "    ############    ",
            "  ################  ",
            " ##++++######++++## ",
            "##+++++######+++++##",
            "#+++  +######+  +++#",
            "#++   +######+   ++#",
            "#++   +######+   ++#",
            "##+   +######+   +##",
            "###   +######+   ###",
            "###   ++++++++   ###",
            " #    ++++++++    # ",
            "      ++++++++      ",
            "      ########      ",
            "     ####  ####     ",
            "     #++#  #++#     ",
            "     #++#  #++#     ",
            "     #++#  #++#     ",
            "     #++#  #++#     ",
            "     #++#  #++#     ",
            "     #++#  #++#     ",
            "     #++#  #++#     ",
            "     #++#  #++#     ",
            "    #####  #####    ",
            "    #####  #####    ",
            "   ######  ######   ",
            "   ######  ######   ",
        ],
    ),
    // Thrown and fired things.
    ("ARROW", &["     +", "######", "     +"]),
    ("KNIFE", &["++###", "     "]),
    ("SPEAR", &["+++++++##", "         "]),
    ("BOLT", &["#####"]),
    ("BOOMERANG", &["## ", "  #", "## "]),
    ("SLASH", &["  ## ", "    #", "    #", "    #", "  ## "]),
    (
        "WIDESLASH",
        &[
            "  ###  ", "     # ", "      #", "      #", "      #", "     # ", "  ###  ",
        ],
    ),
];

/// Sprites that look the same both ways.
const SYMMETRIC: &[(&str, &[&str])] = &[
    ("BAT1", &["#     #", "##o#o##", " #####", "  + +  "]),
    ("BAT2", &["       ", " #o#o# ", "#######", "#  +  #"]),
    (
        "SPIDER",
        &[" + + + ", "+ ### +", " #o#o# ", "+ ### +", " + + + "],
    ),
    ("THREAD", &["."]),
    ("STONE_PEBBLE", &[".#.", "###"]),
    ("BOMB", &[" .#", "## ", "##+", "## "]),
    ("FIRE1", &[" #  ", " ## ", "#+## ", "++++"]),
    ("FIRE2", &["  # ", " ## ", "##+#", "++++"]),
    ("BOOM1", &[" # # ", "# + #", " +#+ ", "# + #", " # # "]),
    (
        "BOOM2",
        &[
            "#  #  #", " # # # ", "  +#+  ", "##+#+##", "  +#+  ", " # # # ", "#  #  #",
        ],
    ),
    ("SPARK", &["#"]),
    ("ZAP", &["#", "+", "#", "+", "#", "+", "#", "+"]),
    // Things to pick up.
    ("OIL", &[" ## ", " .. ", "+##+", "#++#", "####"]),
    ("HEART", &["++ ++", "#####", " ### ", "  #  "]),
    (
        "THUNDERSTONE",
        &["  #  ", " #+# ", "#+#+#", " #+# ", "  #  "],
    ),
    ("AMMO", &["+ + +", "# # #", "# # #", "#####"]),
    ("PICKUP", &["#####", "#+++#", "#+#+#", "#+++#", "#####"]),
];

/// Icons of the weapons for the status line, eight pixels wide and high.
pub const WEAPON_ICONS: &[(&str, [&str; 8])] = &[
    (
        "KNIFE",
        [
            "        ", "      # ", "     #  ", "    #   ", "   #    ", " ++     ", " +      ",
            "        ",
        ],
    ),
    (
        "SWORD",
        [
            "       #", "      # ", "     #  ", "    #   ", " + #    ", "  #     ", " + +    ",
            "+       ",
        ],
    ),
    (
        "AXE",
        [
            "   ##   ", "  ####  ", "  ###+  ", "   #+   ", "    +   ", "    +   ", "    +   ",
            "    +   ",
        ],
    ),
    (
        "FLAIL",
        [
            "     .# ", "    . ##", "   .    ", "  +     ", " +      ", "+       ", "        ",
            "        ",
        ],
    ),
    (
        "SPEAR",
        [
            "       #", "      ##", "     +  ", "    +   ", "   +    ", "  +     ", " +      ",
            "+       ",
        ],
    ),
    (
        "DAGGERS",
        [
            "   #  # ", "  #  #  ", " #  #   ", "+  +    ", "        ", "        ", "        ",
            "        ",
        ],
    ),
    (
        "SLING",
        [
            "  +  +  ", "  +  +  ", "   ++   ", "   ++   ", "   ++   ", "        ", "   ##   ",
            "   ##   ",
        ],
    ),
    (
        "BOW",
        [
            "  #+    ", "  # +   ", "  #  +  ", "  #   + ", "  #   + ", "  #  +  ", "  # +   ",
            "  #+    ",
        ],
    ),
    (
        "CROSSBOW",
        [
            "        ", "   +    ", "  + +   ", "########", "  + +   ", "   +    ", "   #    ",
            "   #    ",
        ],
    ),
    (
        "BOMBS",
        [
            "     .# ", "    .   ", "  ###   ", " ####+  ", " #####  ", " #####  ", "  ###   ",
            "        ",
        ],
    ),
    (
        "FIREPOT",
        [
            "   #    ", "  # #   ", "   #    ", "  +++   ", " ++#++  ", " +###+  ", " +++++  ",
            "  +++   ",
        ],
    ),
    (
        "BOOMERANG",
        [
            "##      ", "####    ", "  ###   ", "   ###  ", "   ###  ", "  ###   ", "####    ",
            "##      ",
        ],
    ),
    (
        "STAFF",
        [
            "  #  #  ", "   ##   ", "  +##+  ", "   ++   ", "   ++   ", "   ++   ", "   ++   ",
            "   ++   ",
        ],
    ),
];

/// All sprites, in the order of their numbers.
pub fn sprites() -> Vec<Sprite> {
    let mut out = Vec::new();
    for (name, art) in FACING {
        let right = Sprite::parse(&format!("{name}_R"), art);
        let left = right.mirrored(&format!("{name}_L"));
        out.push(right);
        out.push(left);
    }
    for (name, art) in SYMMETRIC {
        out.push(Sprite::parse(name, art));
    }
    for (name, art) in WEAPON_ICONS {
        out.push(Sprite::parse(&format!("ICON_{name}"), art));
    }
    out
}

/// The font: 5 by 7 pixels in an 8 by 8 cell, for the characters from
/// space to `Z`.
pub const FONT: &[(char, [&str; 7])] = &[
    (' ', ["     "; 7]),
    (
        '!',
        [
            "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "     ", "  #  ",
        ],
    ),
    (
        '\'',
        [
            "  #  ", "  #  ", "     ", "     ", "     ", "     ", "     ",
        ],
    ),
    (
        '*',
        [
            "     ", " # # ", "#####", "#####", " ### ", "  #  ", "     ",
        ],
    ),
    (
        ',',
        [
            "     ", "     ", "     ", "     ", "     ", "  #  ", " #   ",
        ],
    ),
    (
        '-',
        [
            "     ", "     ", "     ", " ### ", "     ", "     ", "     ",
        ],
    ),
    (
        '.',
        [
            "     ", "     ", "     ", "     ", "     ", "     ", "  #  ",
        ],
    ),
    (
        '/',
        [
            "    #", "   # ", "   # ", "  #  ", " #   ", " #   ", "#    ",
        ],
    ),
    (
        '0',
        [
            " ### ", "#   #", "#  ##", "# # #", "##  #", "#   #", " ### ",
        ],
    ),
    (
        '1',
        [
            "  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### ",
        ],
    ),
    (
        '2',
        [
            " ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####",
        ],
    ),
    (
        '3',
        [
            "#####", "   # ", "  #  ", "   # ", "    #", "#   #", " ### ",
        ],
    ),
    (
        '4',
        [
            "   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # ",
        ],
    ),
    (
        '5',
        [
            "#####", "#    ", "#### ", "    #", "    #", "#   #", " ### ",
        ],
    ),
    (
        '6',
        [
            "  ## ", " #   ", "#    ", "#### ", "#   #", "#   #", " ### ",
        ],
    ),
    (
        '7',
        [
            "#####", "    #", "   # ", "  #  ", " #   ", " #   ", " #   ",
        ],
    ),
    (
        '8',
        [
            " ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### ",
        ],
    ),
    (
        '9',
        [
            " ### ", "#   #", "#   #", " ####", "    #", "   # ", " ##  ",
        ],
    ),
    (
        ':',
        [
            "     ", "  #  ", "     ", "     ", "     ", "  #  ", "     ",
        ],
    ),
    (
        'A',
        [
            " ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #",
        ],
    ),
    (
        'B',
        [
            "#### ", "#   #", "#   #", "#### ", "#   #", "#   #", "#### ",
        ],
    ),
    (
        'C',
        [
            " ### ", "#   #", "#    ", "#    ", "#    ", "#   #", " ### ",
        ],
    ),
    (
        'D',
        [
            "###  ", "#  # ", "#   #", "#   #", "#   #", "#  # ", "###  ",
        ],
    ),
    (
        'E',
        [
            "#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####",
        ],
    ),
    (
        'F',
        [
            "#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#    ",
        ],
    ),
    (
        'G',
        [
            " ### ", "#   #", "#    ", "# ###", "#   #", "#   #", " ####",
        ],
    ),
    (
        'H',
        [
            "#   #", "#   #", "#   #", "#####", "#   #", "#   #", "#   #",
        ],
    ),
    (
        'I',
        [
            " ### ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### ",
        ],
    ),
    (
        'J',
        [
            "  ###", "   # ", "   # ", "   # ", "   # ", "#  # ", " ##  ",
        ],
    ),
    (
        'K',
        [
            "#   #", "#  # ", "# #  ", "##   ", "# #  ", "#  # ", "#   #",
        ],
    ),
    (
        'L',
        [
            "#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####",
        ],
    ),
    (
        'M',
        [
            "#   #", "## ##", "# # #", "# # #", "#   #", "#   #", "#   #",
        ],
    ),
    (
        'N',
        [
            "#   #", "#   #", "##  #", "# # #", "#  ##", "#   #", "#   #",
        ],
    ),
    (
        'O',
        [
            " ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
    ),
    (
        'P',
        [
            "#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    ",
        ],
    ),
    (
        'Q',
        [
            " ### ", "#   #", "#   #", "#   #", "# # #", "#  # ", " ## #",
        ],
    ),
    (
        'R',
        [
            "#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #",
        ],
    ),
    (
        'S',
        [
            " ####", "#    ", "#    ", " ### ", "    #", "    #", "#### ",
        ],
    ),
    (
        'T',
        [
            "#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
    ),
    (
        'U',
        [
            "#   #", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
    ),
    (
        'V',
        [
            "#   #", "#   #", "#   #", "#   #", "#   #", " # # ", "  #  ",
        ],
    ),
    (
        'W',
        [
            "#   #", "#   #", "#   #", "# # #", "# # #", "# # #", " # # ",
        ],
    ),
    (
        'X',
        [
            "#   #", "#   #", " # # ", "  #  ", " # # ", "#   #", "#   #",
        ],
    ),
    (
        'Y',
        [
            "#   #", "#   #", " # # ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
    ),
    (
        'Z',
        [
            "#####", "    #", "   # ", "  #  ", " #   ", "#    ", "#####",
        ],
    ),
];

/// The glyph of a font character as 8 rows of 8 levels.
pub fn glyph(rows: &[&str; 7]) -> [[u8; 8]; 8] {
    let mut out = [[0; 8]; 8];
    for (r, row) in rows.iter().enumerate() {
        for (c, ch) in row.chars().enumerate() {
            out[r][c + 1] = level(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tile_has_eight_by_eight_pixels() {
        for theme in 0..THEMES {
            for kind in 0..16 {
                for top in [false, true] {
                    let p = tile_picture(kind, theme, top);
                    assert_eq!(p.len(), 8);
                }
            }
        }
    }

    #[test]
    fn air_is_only_a_faint_back_wall() {
        for theme in 0..THEMES {
            assert!(tile_picture(tile::AIR, theme, false)
                .iter()
                .flatten()
                .all(|&v| v <= 1));
        }
    }

    #[test]
    fn rock_under_air_has_a_bright_edge() {
        let p = tile_picture(tile::ROCK, 1, true);
        assert!(p[0].contains(&3));
        let q = tile_picture(tile::ROCK, 1, false);
        assert!(q[0].iter().all(|&v| v < 3));
    }

    #[test]
    fn sprites_have_even_rows() {
        for s in sprites() {
            assert!(s.height() > 0, "{}", s.name);
            assert!(s.rows.iter().all(|r| r.len() == s.width()), "{}", s.name);
        }
    }

    #[test]
    fn guardians_are_several_times_the_hero() {
        let all = sprites();
        let find = |n: &str| all.iter().find(|s| s.name == n).unwrap().clone();
        let hero = find("HERO_STAND_R");
        let ogre = find("OGRE_R");
        assert!(ogre.width() >= 4 * hero.width());
        assert!(ogre.height() >= 4 * hero.height());
        let rat = find("RAT1_R");
        assert!(rat.height() < hero.height());
    }

    #[test]
    fn the_font_has_five_pixel_rows() {
        for (c, rows) in FONT {
            assert!(rows.iter().all(|r| r.len() == 5), "{c}");
        }
    }
}
