// SPDX-License-Identifier: Apache-2.0

//! The world: chunk templates, the maze of chunks, halls, and what is placed
//! in them.
//!
//! The world is tall: the hero starts at the bottom and climbs to the ruins
//! under the sky. A chunk owns its bottom row, the floor, and its right
//! column, the wall, so floors and walls are one tile thick.

use crate::art::tile::{self, *};
use std::collections::{HashMap, VecDeque};

/// The seed of the released world.
pub const SEED: u64 = 2119;

/// Chunks across and down.
pub const CW: usize = 24;
pub const CH: usize = 32;
/// The maps of the game have a row of this many chunks. What lies past the
/// world is rock.
pub const MAP_W: usize = 64;
/// The maps of the rooms have a row of this many.
pub const ROOM_W: usize = 32;
/// Tiles across and down.
pub const WW: usize = CW * 8;
pub const WH: usize = CH * 8;

/// The chunk rows of sky, and the row of the surface.
pub const SKY_ROWS: usize = 2;
pub const SURFACE_ROW: usize = 2;

/// Edge bits of a template: which neighbors it joins.
pub const L: u8 = 1;
pub const R: u8 = 2;
pub const U: u8 = 4;
pub const D: u8 = 8;

/// The regions from the top: ruins, catacombs, cisterns, mines.
pub const REGIONS: usize = 4;
/// Chunk rows in a region. A row of rock is under the lowest region.
pub const REGION_ROWS: usize = 7;
/// Halls in a region.
pub const REGION_HALLS: usize = 3;
/// The number of halls, one for each thunder stone.
pub const HALLS: usize = REGIONS * REGION_HALLS;
/// The most rooms between the main way and a hall.
pub const MAX_BRANCH: usize = 3;

/// The mark of a template without a torch or a stone.
pub const NONE: u8 = 0xff;

/// The most rooms that the search for the way in the game has room for.
pub const MAX_ROOMS: usize = 256;

/// Kinds of things placed by the generator.
pub mod place {
    pub const STONE: u8 = 1;
    pub const GUARDIAN: u8 = 2;
    pub const ALTAR: u8 = 4;
    pub const START: u8 = 5;
}

/// A small deterministic random number generator (xorshift).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.max(1))
    }
    fn step(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// A number below `n`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.step() % n as u64) as usize
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

pub type Tiles = [[u8; 8]; 8];

/// One chunk template.
#[derive(Clone, PartialEq)]
pub struct Template {
    pub tiles: Tiles,
    pub flags: u8,
}

/// A template flag: the chunk is part of a hall.
pub const F_HALL: u8 = 1;
/// A template flag: the chunk is on the surface or in the sky.
pub const F_SURFACE: u8 = 2;

/// Something placed by the generator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub x: u16,
    pub y: u16,
    pub kind: u8,
    pub arg: u8,
}

/// An enemy and the tile where it waits for the hero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enemy {
    pub x: u8,
    pub y: u8,
    pub kind: u8,
}

/// Kinds of enemies.
pub mod enemy {
    /// Walks on its floor.
    pub const RAT: u8 = 1;
    /// Flies.
    pub const BAT: u8 = 2;
    /// Hangs under the ceiling and drops.
    pub const SPIDER: u8 = 3;
}

/// The hearts of a hero that is well.
pub const HP_FULL: usize = 8;

/// The most enemies the game can keep in mind.
pub const MAX_ENEMIES: usize = 120;

pub struct World {
    pub templates: Vec<Template>,
    /// The template of each chunk, row by row.
    pub chunks: Vec<u8>,
    /// Which neighbors each chunk joins: the bits L, R, U and D.
    pub edges: Vec<u8>,
    /// The theme of each chunk row and group of eight chunk columns.
    pub themes: Vec<u8>,
    pub placed: Vec<Placed>,
    pub enemies: Vec<Enemy>,
    pub start: (u16, u16),
}

impl World {
    pub fn tile(&self, x: usize, y: usize) -> u8 {
        if x >= WW || y >= WH {
            return ROCK;
        }
        let t = &self.templates[self.chunks[(y / 8) * CW + x / 8] as usize];
        t.tiles[y % 8][x % 8]
    }

    pub fn theme(&self, x: usize, y: usize) -> usize {
        self.themes[(y / 8) * (MAP_W / 8) + x / 64] as usize
    }
}

// ----------------------------------------------------------------------
// Movement, for the checks of the templates and of the world.

/// How the hero moves, in tiles: jumps up to two tiles high and three
/// across.
pub const JUMP_UP: i32 = 2;
pub const JUMP_ACROSS: i32 = 3;

/// A view of tiles for the movement check.
pub trait Grid {
    fn at(&self, x: i32, y: i32) -> u8;
}

fn free(g: &impl Grid, x: i32, y: i32) -> bool {
    let t = g.at(x, y);
    !tile::solid(t) && !tile::hurts(t)
}

fn supported(g: &impl Grid, x: i32, y: i32) -> bool {
    let below = g.at(x, y + 1);
    tile::solid(below) || below == PLAT || below == LADDER || tile::climb(g.at(x, y))
}

/// Where the hero comes to rest when it falls from (x, y).
fn fall(g: &impl Grid, x: i32, mut y: i32, height: i32) -> Option<(i32, i32)> {
    loop {
        if !free(g, x, y) {
            return None;
        }
        if supported(g, x, y) {
            return Some((x, y));
        }
        if y >= height - 1 {
            return None;
        }
        y += 1;
    }
}

/// What the hero does in a move.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum How {
    Walk,
    Climb,
    Jump,
}

/// A place the hero can reach in one move, and how.
pub type Move = (i32, i32, How);

/// The places the hero can reach in one move from (x, y).
pub fn moves(g: &impl Grid, x: i32, y: i32, height: i32, out: &mut Vec<Move>) {
    out.clear();
    let here = g.at(x, y);
    for dx in [-1, 1] {
        if let Some((x, y)) = fall(g, x + dx, y, height) {
            out.push((x, y, How::Walk));
        }
    }
    // Down a ladder or a rope.
    if (tile::climb(here) || tile::climb(g.at(x, y + 1))) && free(g, x, y + 1) {
        let (x, y) = fall(g, x, y + 1, height).unwrap_or((x, y + 1));
        out.push((x, y, How::Climb));
    }
    // Up a ladder or a rope.
    if tile::climb(here) && free(g, x, y - 1) {
        out.push((x, y - 1, How::Climb));
    }
    if supported(g, x, y) {
        for up in 1..=JUMP_UP {
            if !free(g, x, y - up) {
                break;
            }
            for dir in [-1, 1] {
                for across in 0..=JUMP_ACROSS {
                    // Up first, then across at the top of the jump.
                    let clear = (0..=across).all(|a| free(g, x + dir * a, y - up));
                    if !clear {
                        break;
                    }
                    if let Some((x, y)) = fall(g, x + dir * across, y - up, height) {
                        out.push((x, y, How::Jump));
                    }
                }
            }
        }
    }
}

/// Everything the hero can reach from `start`.
pub fn reach(g: &impl Grid, width: i32, height: i32, start: (i32, i32)) -> Vec<bool> {
    let mut seen = vec![false; (width * height) as usize];
    let mut queue = VecDeque::new();
    if let Some(s) = fall(g, start.0, start.1, height) {
        seen[(s.1 * width + s.0) as usize] = true;
        queue.push_back(s);
    }
    let mut next = Vec::new();
    while let Some((x, y)) = queue.pop_front() {
        moves(g, x, y, height, &mut next);
        for &(nx, ny, _) in &next {
            if nx < 0 || ny < 0 || nx >= width || ny >= height {
                continue;
            }
            let i = (ny * width + nx) as usize;
            if !seen[i] {
                seen[i] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    seen
}

/// A template with the floor of the chunk above as its ceiling and its
/// neighbors' walls beside it, for checking one template alone.
struct TemplateGrid<'a>(&'a Tiles, u8);

impl Grid for TemplateGrid<'_> {
    fn at(&self, x: i32, y: i32) -> u8 {
        if (0..8).contains(&x) && (0..8).contains(&y) {
            return self.0[y as usize][x as usize];
        }
        // The hole of a ladder in the ceiling.
        if y == -1 && x == 3 && self.1 & U != 0 {
            return LADDER;
        }
        ROCK
    }
}

/// The tile where the hero enters through an edge.
fn entry(edge: u8) -> (i32, i32) {
    match edge {
        L => (0, 6),
        R => (7, 6),
        U => (3, 0),
        _ => (3, 7),
    }
}

/// Whether every opening of a template can be reached from every other.
pub fn template_ok(tiles: &Tiles, edges: u8) -> bool {
    let g = TemplateGrid(tiles, edges);
    let opens: Vec<u8> = [L, R, U, D]
        .into_iter()
        .filter(|e| edges & e != 0)
        .collect();
    for &a in &opens {
        let seen = reach(&g, 8, 8, entry(a));
        for &b in &opens {
            let (x, y) = entry(b);
            let ok = match b {
                // The top of the ladder, right under the hole.
                U => seen[3] && tile::climb(tiles[0][3]),
                // Standing on the ladder in the floor, or right above it.
                D => seen[7 * 8 + 3] || seen[6 * 8 + 3],
                // Anywhere in the doorway column.
                _ => (0..7).any(|yy| seen[yy * 8 + x as usize]) && y >= 0,
            };
            if !ok {
                return false;
            }
        }
    }
    true
}

// ----------------------------------------------------------------------
// Templates.

/// The bare chunk: its floor and, where it joins no one, its right wall.
fn bare(edges: u8, rope: bool) -> Tiles {
    let mut t = [[AIR; 8]; 8];
    t[7] = [ROCK; 8];
    // The right wall is WALL above the floor, because ROCK shows only its
    // top: a wall of rock in the open is invisible, and its foot looks like
    // a hole in the floor.
    if edges & R == 0 {
        for row in t.iter_mut().take(7) {
            row[7] = WALL;
        }
    }
    if edges & U != 0 {
        for row in t.iter_mut().take(7) {
            row[3] = if rope { ROPE } else { LADDER };
        }
    }
    if edges & D != 0 {
        t[7][3] = LADDER;
    }
    t
}

/// The tiles that must stay clear.
fn kept(edges: u8) -> Vec<(usize, usize)> {
    let mut keep = Vec::new();
    if edges & (U | D) != 0 {
        for r in 0..8 {
            keep.push((r, 3));
        }
        keep.push((6, 2));
        keep.push((6, 4));
    }
    if edges & L != 0 {
        keep.extend([(4, 0), (5, 0), (6, 0)]);
    }
    if edges & R != 0 {
        keep.extend([(4, 7), (5, 7), (6, 7), (4, 6), (5, 6), (6, 6)]);
    }
    keep
}

fn set_if_free(t: &mut Tiles, keep: &[(usize, usize)], r: usize, c: usize, v: u8) {
    if t[r][c] == AIR && !keep.contains(&(r, c)) {
        t[r][c] = v;
    }
}

/// Adds one interior feature.
fn feature(t: &mut Tiles, edges: u8, kind: usize, rng: &mut Rng) {
    let keep = kept(edges);
    let side = if rng.chance(50) { 1 } else { 4 };
    match kind {
        // A bump to jump over.
        1 => set_if_free(t, &keep, 6, [1, 5][rng.below(2)], WALL),
        // A rock two tiles high.
        2 => {
            let c = [1, 5][rng.below(2)];
            set_if_free(t, &keep, 6, c, WALL);
            set_if_free(t, &keep, 5, c, WALL);
        }
        // Spikes on the floor.
        3 => {
            set_if_free(t, &keep, 6, side + 1, SPIKES);
            if rng.chance(50) {
                set_if_free(t, &keep, 6, side, SPIKES);
            }
        }
        // A pool.
        4 => {
            for c in 0..7 {
                set_if_free(t, &keep, 6, c, WATER);
            }
        }
        // A sagging ceiling.
        5 => {
            for c in 0..7 {
                if rng.chance(70) {
                    set_if_free(t, &keep, 0, c, WALL);
                }
            }
        }
        // A wooden ledge.
        6 => {
            let c0 = if edges & (U | D) != 0 { 4 } else { side };
            for c in c0..(c0 + 3).min(7) {
                set_if_free(t, &keep, 3, c, PLAT);
            }
        }
        // A hidden niche behind a cracked wall.
        7 => {
            if edges & R == 0 {
                t[6][6] = BREAK;
                t[5][6] = BREAK;
            }
        }
        // Crumbling floor.
        8 => {
            let c = [1, 5][rng.below(2)];
            if t[7][c] == ROCK && !keep.contains(&(7, c)) {
                t[7][c] = CRUMBLE;
            }
        }
        // A rope up to a ledge.
        9 => {
            let c = if edges & (U | D) != 0 {
                5
            } else {
                1 + rng.below(3)
            };
            set_if_free(t, &keep, 2, c + 1, PLAT);
            for r in 2..7 {
                set_if_free(t, &keep, r, c, ROPE);
            }
        }
        // Thorns on the ceiling.
        10 => {
            for c in [1, 5] {
                set_if_free(t, &keep, 0, c, HAZARD);
            }
        }
        _ => {}
    }
}

/// Rough rock: bumps on the floor, rock hanging from the ceiling, roots.
fn roughen(t: &mut Tiles, edges: u8, rng: &mut Rng) {
    let keep = kept(edges);
    for c in 0..7 {
        if rng.chance(18) {
            set_if_free(t, &keep, 0, c, WALL);
        }
    }
    for c in 1..6 {
        if rng.chance(8) && t[6][c - 1] == AIR && t[6][c + 1] == AIR {
            set_if_free(t, &keep, 6, c, WALL);
        }
    }
}

/// Hangs a torch on the back wall, where there is room for it.
fn hang_torch(t: &mut Tiles, rng: &mut Rng) {
    let mut spots = [(3, 1), (3, 5), (2, 5), (2, 1), (4, 5), (4, 1)];
    if rng.chance(50) {
        spots.swap(0, 1);
    }
    if let Some(&(r, c)) = spots.iter().find(|&&(r, c)| t[r][c] == AIR) {
        t[r][c] = TORCH;
    }
}

/// The variants of each edge combination.
pub const VARIANTS: usize = 11;

fn standard(edges: u8, variant: usize, rng: &mut Rng) -> Template {
    let rope = edges & U != 0 && variant % 3 == 2;
    for _attempt in 0..300 {
        let mut t = bare(edges, rope);
        feature(&mut t, edges, variant % VARIANTS, rng);
        if variant >= 4 && rng.chance(60) {
            feature(&mut t, edges, rng.below(VARIANTS), rng);
        }
        roughen(&mut t, edges, rng);
        if template_ok(&t, edges) {
            hang_torch(&mut t, rng);
            return Template { tiles: t, flags: 0 };
        }
    }
    let mut t = bare(edges, rope);
    hang_torch(&mut t, rng);
    assert!(template_ok(&t, edges), "bare template {edges} fails");
    Template { tiles: t, flags: 0 }
}

/// Solid rock. It has a wall on its right where a room is there, and at its
/// bottom, the ceiling of a room under it.
fn rock(right: bool, below: bool) -> Template {
    let mut tiles = [[ROCK; 8]; 8];
    if right {
        for row in &mut tiles {
            row[7] = WALL;
        }
    }
    if below {
        tiles[7] = [WALL; 8];
    }
    Template { tiles, flags: 0 }
}

fn open_air() -> Template {
    Template {
        tiles: [[AIR; 8]; 8],
        flags: F_SURFACE,
    }
}

/// A surface chunk: ground at the bottom, ruins on it, open at the sides.
fn surface(variant: usize, down: bool, rng: &mut Rng) -> Template {
    let mut t = [[AIR; 8]; 8];
    t[7] = [GRASS; 8];
    match variant % 6 {
        1 => {
            let c = 1 + rng.below(5);
            t[6][c] = WALL;
            t[5][c] = WALL;
            t[6][c + 1] = WALL;
        }
        2 => {
            t[6][0] = WALL;
            t[5][0] = WALL;
            t[6][6] = WALL;
            t[5][6] = WALL;
            for c in 0..7 {
                t[4][c] = PLAT;
            }
        }
        3 => {
            t[5][1] = TORCH;
            t[5][5] = WALL;
            t[6][5] = WALL;
        }
        4 => {
            t[6][4] = WALL;
            t[6][5] = WALL;
        }
        5 => t[6][1] = HAZARD,
        _ => {}
    }
    if down {
        for row in t.iter_mut().take(7) {
            for c in 2..5 {
                if row[c] != PLAT {
                    row[c] = AIR;
                }
            }
        }
        t[7][3] = LADDER;
    }
    Template {
        tiles: t,
        flags: F_SURFACE,
    }
}

/// The doors of a hall: on its left, on its right or both.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Doors {
    pub left: bool,
    pub right: bool,
}

/// A hall of 4 by 2 chunks, cut into its eight templates. Its doors are at
/// the bottom of its sides. The stone lies at the end away from the door.
fn hall(design: usize, doors: Doors) -> Vec<Template> {
    let mut big = [[AIR; 32]; 16];
    big[15] = [ROCK; 32];
    for (r, row) in big.iter_mut().enumerate().take(15) {
        // The hall's own right wall; the left wall is its neighbor's.
        if r < 8 || !doors.right {
            row[31] = WALL;
        }
    }
    for c in 0..32 {
        if c % 9 != 4 {
            big[0][c] = ROCK;
        }
    }
    match design {
        0 => {
            for c in 3..10 {
                big[10][c] = PLAT;
            }
            for c in 21..28 {
                big[10][c] = PLAT;
            }
            for c in 12..19 {
                big[5][c] = PLAT;
            }
            for c in [0, 11, 20] {
                big[13][c..c + 2].fill(PLAT);
            }
        }
        1 => {
            for c in 15..17 {
                big[14][c] = SPIKES;
            }
            for c in 10..21 {
                big[11][c] = PLAT;
            }
            for c in 2..6 {
                big[7][c] = PLAT;
            }
            for c in 25..29 {
                big[7][c] = PLAT;
            }
            big[13][8..10].fill(PLAT);
            big[9][7..9].fill(PLAT);
            big[9][22..24].fill(PLAT);
        }
        _ => {
            for c in [7, 15, 24] {
                for r in 1..4 {
                    big[r][c] = WALL;
                }
            }
            for c in 10..21 {
                big[9][c] = PLAT;
            }
            big[14][6] = WALL;
            big[14][25] = WALL;
            big[12][7..9].fill(PLAT);
            big[11][8..10].fill(PLAT);
        }
    }
    big[14][if doors.left { 29 } else { 2 }] = STONE;
    let mut out = Vec::new();
    for cy in 0..2 {
        for cx in 0..4 {
            let mut t = [[AIR; 8]; 8];
            for (r, row) in t.iter_mut().enumerate() {
                for (c, v) in row.iter_mut().enumerate() {
                    *v = big[cy * 8 + r][cx * 8 + c];
                }
            }
            if cy == 0 {
                let c = if cx < 2 { 5 } else { 2 };
                if t[6][c] == AIR {
                    t[6][c] = TORCH;
                }
            }
            out.push(Template {
                tiles: t,
                flags: F_HALL,
            });
        }
    }
    out
}

/// The altar and the gate before it, on the surface.
fn altar() -> Vec<Template> {
    let mut a = [[AIR; 8]; 8];
    let mut b = [[AIR; 8]; 8];
    a[7] = [GRASS; 8];
    b[7] = [GRASS; 8];
    for r in 3..7 {
        a[r][2] = GATE;
    }
    a[2][2] = WALL;
    for c in 5..8 {
        a[6][c] = ALTAR;
    }
    for c in 0..3 {
        b[6][c] = ALTAR;
    }
    // A gate on each side: the surface leads to the altar from both.
    for r in 3..7 {
        b[r][5] = GATE;
    }
    b[2][5] = WALL;
    [a, b]
        .into_iter()
        .map(|tiles| Template {
            tiles,
            flags: F_SURFACE,
        })
        .collect()
}

// ----------------------------------------------------------------------
// The world.

/// The first chunk row of a region.
pub fn region_row(region: usize) -> usize {
    SURFACE_ROW + 1 + region * REGION_ROWS
}

/// The region of a chunk row: ruins, catacombs, cisterns, mines.
pub fn band(cy: usize) -> usize {
    (cy.saturating_sub(SURFACE_ROW + 1) / REGION_ROWS).min(REGIONS - 1)
}

type Cell = (usize, usize);

/// The plan of a region: a main way from the bottom row to the top row, and
/// halls, each with the rooms of its side way from the main way to its door.
struct Region {
    way: Vec<Cell>,
    halls: Vec<HallPlan>,
}

struct HallPlan {
    at: Cell,
    doors: Doors,
    /// From the room on the main way to the room at the door.
    side: Vec<Cell>,
}

/// The rooms of a main way in one region.
const WAY_ROOMS: std::ops::RangeInclusive<usize> = 24..=34;

/// Tries to plan a region whose main way comes in from below at column
/// `from`. `near` is the most rooms from there to the first hall. `exit`
/// says which columns the way may leave at.
fn plan_region(
    rng: &mut Rng,
    region: usize,
    from: usize,
    near: usize,
    exit: impl Fn(usize) -> bool,
) -> Option<Region> {
    let top = region_row(region);
    let bottom = top + REGION_ROWS - 1;
    let idx = |(x, y): Cell| y * CW + x;
    let mut used = vec![false; CW * CH];
    // The halls, with a chunk between them.
    let mut at: Vec<Cell> = Vec::new();
    for _ in 0..REGION_HALLS {
        let x = 1 + rng.below(CW - 5);
        let y = top + rng.below(REGION_ROWS - 1);
        if at
            .iter()
            .any(|&(hx, hy)| x < hx + 6 && hx < x + 6 && y < hy + 3 && hy < y + 3)
        {
            return None;
        }
        at.push((x, y));
        for dy in 0..2 {
            for dx in 0..4 {
                used[idx((x + dx, y + dy))] = true;
            }
        }
    }
    if used[idx((from, bottom))] {
        return None;
    }
    // The main way: a random walk that never crosses itself and likes to
    // go on in its direction.
    let mut way = vec![(from, bottom)];
    used[idx((from, bottom))] = true;
    let mut last = (0i32, -1i32);
    loop {
        let (x, y) = *way.last().unwrap();
        if y == top && way.len() >= *WAY_ROOMS.start() && exit(x) {
            break;
        }
        if way.len() >= *WAY_ROOMS.end() {
            return None;
        }
        let mut choices = Vec::new();
        for (d, weight) in [((-1, 0), 4), ((1, 0), 4), ((0, -1), 2), ((0, 1), 1)] {
            let (nx, ny) = (x as i32 + d.0, y as i32 + d.1);
            if nx < 0 || nx >= CW as i32 || ny < top as i32 || ny > bottom as i32 {
                continue;
            }
            let n = (nx as usize, ny as usize);
            if !used[idx(n)] {
                let weight = if d == last && d.1 == 0 {
                    weight * 3
                } else {
                    weight
                };
                choices.extend(std::iter::repeat_n((n, d), weight));
            }
        }
        if choices.is_empty() {
            return None;
        }
        let (n, d) = choices[rng.below(choices.len())];
        used[idx(n)] = true;
        way.push(n);
        last = d;
    }
    // The side ways to the halls: the shortest through unused chunks.
    let mut halls = Vec::new();
    let mut nearest = usize::MAX;
    for &(hx, hy) in &at {
        let door_cells = [(hx.wrapping_sub(1), hy + 1), (hx + 4, hy + 1)];
        let mut best: Option<(usize, Vec<Cell>)> = None;
        for (side, &door) in door_cells.iter().enumerate() {
            if door.0 >= CW {
                continue;
            }
            if let Some(path) = side_way(&way, &used, door, top, bottom) {
                if best.as_ref().is_none_or(|(_, b)| path.len() < b.len()) {
                    best = Some((side, path));
                }
            }
        }
        let (side, path) = best?;
        for &c in &path {
            used[idx(c)] = true;
        }
        let start = way.iter().position(|c| *c == path[0]).unwrap();
        nearest = nearest.min(start + path.len());
        // A hall whose other door is on the main way too is a short cut.
        let other = door_cells[1 - side];
        let both = other.0 < CW && way.contains(&other);
        halls.push(HallPlan {
            at: (hx, hy),
            doors: Doors {
                left: side == 0 || both,
                right: side == 1 || both,
            },
            side: path,
        });
    }
    (nearest <= near).then_some(Region { way, halls })
}

/// The shortest way from a room of the main way to `door`, through chunks
/// that are not used. At most MAX_BRANCH rooms are new.
fn side_way(
    way: &[Cell],
    used: &[bool],
    door: Cell,
    top: usize,
    bottom: usize,
) -> Option<Vec<Cell>> {
    if way.contains(&door) {
        return Some(vec![door]);
    }
    if used[door.1 * CW + door.0] {
        return None;
    }
    // From the door to the main way.
    let mut paths = VecDeque::from([vec![door]]);
    let mut seen = vec![door];
    while let Some(path) = paths.pop_front() {
        let (x, y) = *path.last().unwrap();
        for n in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if n.0 >= CW || n.1 < top || n.1 > bottom || seen.contains(&n) {
                continue;
            }
            let mut longer = path.clone();
            longer.push(n);
            if way.contains(&n) {
                longer.reverse();
                return Some(longer);
            }
            if !used[n.1 * CW + n.0] && path.len() < MAX_BRANCH {
                seen.push(n);
                paths.push_back(longer);
            }
        }
    }
    None
}

/// The number of rooms from `from` to every room, by the edges.
fn distances(w: &World, from: Cell) -> Vec<Option<usize>> {
    let mut out = vec![None; CW * CH];
    out[from.1 * CW + from.0] = Some(0);
    let mut queue = VecDeque::from([from]);
    while let Some((x, y)) = queue.pop_front() {
        let d = out[y * CW + x].unwrap();
        for (bit, nx, ny) in [
            (L, x.wrapping_sub(1), y),
            (R, x + 1, y),
            (U, x, y.wrapping_sub(1)),
            (D, x, y + 1),
        ] {
            if w.edges[y * CW + x] & bit != 0 && out[ny * CW + nx].is_none() {
                out[ny * CW + nx] = Some(d + 1);
                queue.push_back((nx, ny));
            }
        }
    }
    out
}

/// Puts enemies into the rooms: none within two rooms of the start, and more
/// of them higher up. The rooms come in the order of the way.
fn place_enemies(w: &World, regions: &[Region], rng: &mut Rng) -> Vec<Enemy> {
    let mut out = Vec::new();
    for (level, plan) in regions.iter().enumerate() {
        let sides = plan.halls.iter().flat_map(|h| h.side.iter().skip(1));
        for &(cx, cy) in plan.way.iter().chain(sides) {
            if rng.chance(34 + 8 * level) {
                let first = rng.below(3);
                out.extend((0..3).find_map(|k| spot(w, cx, cy, (first + k) % 3, rng)));
            }
        }
        // The halls have bats, and a rat.
        for hall in &plan.halls {
            let (cx, cy) = hall.at;
            out.extend(spot(w, cx + 1 + rng.below(2), cy + 1, 0, rng));
            for _ in 0..1 + level / 2 {
                out.extend(spot(w, cx + 1 + rng.below(2), cy, 1, rng));
            }
        }
    }
    let far = distances(w, (w.start.0 as usize / 8, w.start.1 as usize / 8));
    out.retain(|e| far[e.y as usize / 8 * CW + e.x as usize / 8] > Some(2));
    out
}

/// A place for an enemy in a room: 0 a rat, 1 a bat, 2 a spider.
fn spot(w: &World, cx: usize, cy: usize, kind: usize, rng: &mut Rng) -> Option<Enemy> {
    let t = |c: usize, r: usize| w.tile(cx * 8 + c, cy * 8 + r);
    let air = |c: usize, r: usize| t(c, r) == AIR || t(c, r) == TORCH;
    let c0 = rng.below(7);
    let (c, r, kind) = (0..7).map(|i| (c0 + i) % 7).find_map(|c| match kind {
        // A floor of three tiles to walk on.
        0 => (c < 5 && (c..c + 3).all(|c| air(c, 6) && tile::solid(t(c, 7)))).then_some((
            c,
            6,
            enemy::RAT,
        )),
        // Room to come down to the hero.
        1 => (c < 6 && (c..c + 2).all(|c| (2..7).all(|r| air(c, r)))).then_some((c, 2, enemy::BAT)),
        _ => {
            let top = (0..3).find(|&r| air(c, r))?;
            // The ceiling must be solid, and nothing in its way down.
            let over = w.tile(cx * 8 + c, (cy * 8 + top).checked_sub(1)?);
            (tile::solid(over) && (top..7).all(|r| air(c, r))).then_some((c, top, enemy::SPIDER))
        }
    })?;
    Some(Enemy {
        x: (cx * 8 + c) as u8,
        y: (cy * 8 + r) as u8,
        kind,
    })
}

/// Joins two chunks that share an edge.
fn join(edges: &mut [u8], a: Cell, b: Cell) {
    let (a, b) = (a.min(b), a.max(b));
    let (i, j) = (a.1 * CW + a.0, b.1 * CW + b.0);
    if a.1 == b.1 {
        assert_eq!(a.0 + 1, b.0);
        edges[i] |= R;
        edges[j] |= L;
    } else {
        assert!(a.0 == b.0 && a.1 + 1 == b.1);
        edges[i] |= D;
        edges[j] |= U;
    }
}

/// Builds the world from a seed.
pub fn generate(seed: u64) -> World {
    let mut rng = Rng::new(seed);
    let mut templates = Vec::new();

    // 0: solid rock, 1: open air.
    templates.push(rock(false, false));
    templates.push(open_air());
    let mut by_edges: HashMap<u8, Vec<u8>> = HashMap::new();
    for edges in 1..16u8 {
        for v in 0..VARIANTS {
            by_edges
                .entry(edges)
                .or_default()
                .push(templates.len() as u8);
            templates.push(standard(edges, v, &mut rng));
        }
    }
    let mut surface_plain = Vec::new();
    let mut surface_down = Vec::new();
    for v in 0..10 {
        surface_plain.push(templates.len() as u8);
        templates.push(surface(v, false, &mut rng));
    }
    for v in 0..4 {
        surface_down.push(templates.len() as u8);
        templates.push(surface(v, true, &mut rng));
    }
    let rock_first = templates.len() as u8;
    for below in [false, true] {
        for right in [false, true] {
            templates.push(rock(right, below));
        }
    }
    let altar_first = templates.len() as u8;
    templates.extend(altar());

    // The plan, region by region, from the bottom up.
    let altar_x = CW / 2 - 1;
    let mut regions = Vec::new();
    let mut from = CW / 2;
    for region in (0..REGIONS).rev() {
        // The first stone is near the start.
        let near = if region == REGIONS - 1 { 5 } else { usize::MAX };
        let exit = |x: usize| region > 0 || !(altar_x - 1..=altar_x + 2).contains(&x);
        let plan = (0..200_000)
            .find_map(|_| plan_region(&mut rng, region, from, near, exit))
            .expect("a plan of the region");
        from = plan.way.last().unwrap().0;
        regions.push(plan);
    }
    let shaft = from;

    // The edges.
    let idx = |x: usize, y: usize| y * CW + x;
    let mut edges = vec![0u8; CW * CH];
    for plan in &regions {
        for pair in plan.way.windows(2) {
            join(&mut edges, pair[0], pair[1]);
        }
        let &(x, y) = plan.way.last().unwrap();
        join(&mut edges, (x, y), (x, y - 1));
        for hall in &plan.halls {
            for pair in hall.side.windows(2) {
                join(&mut edges, pair[0], pair[1]);
            }
            let (x, y) = hall.at;
            if hall.doors.left {
                join(&mut edges, (x - 1, y + 1), (x, y + 1));
            }
            if hall.doors.right {
                join(&mut edges, (x + 3, y + 1), (x + 4, y + 1));
            }
            for dx in 0..4 {
                join(&mut edges, (x + dx, y), (x + dx, y + 1));
                if dx < 3 {
                    join(&mut edges, (x + dx, y), (x + dx + 1, y));
                    join(&mut edges, (x + dx, y + 1), (x + dx + 1, y + 1));
                }
            }
        }
    }
    for x in 0..CW - 1 {
        join(&mut edges, (x, SURFACE_ROW), (x + 1, SURFACE_ROW));
    }

    // The templates of the chunks.
    let mut chunks = vec![0u8; CW * CH];
    for x in 0..CW {
        for y in 0..SKY_ROWS {
            chunks[idx(x, y)] = 1;
        }
        chunks[idx(x, SURFACE_ROW)] = if x == shaft {
            surface_down[rng.below(surface_down.len())]
        } else {
            surface_plain[rng.below(surface_plain.len())]
        };
    }
    // No ruins beside the altar: from a roof one could jump over the gate.
    for x in [altar_x - 1, altar_x + 2] {
        chunks[idx(x, SURFACE_ROW)] = surface_plain[0];
    }
    chunks[idx(altar_x, SURFACE_ROW)] = altar_first;
    chunks[idx(altar_x + 1, SURFACE_ROW)] = altar_first + 1;
    for plan in &regions {
        let sides = plan.halls.iter().flat_map(|h| &h.side);
        for &(x, y) in plan.way.iter().chain(sides) {
            if chunks[idx(x, y)] == 0 {
                let list = &by_edges[&edges[idx(x, y)]];
                chunks[idx(x, y)] = list[rng.below(list.len())];
            }
        }
    }
    let mut placed = Vec::new();
    let halls = regions.iter().flat_map(|p| &p.halls);
    for (n, hall_plan) in halls.enumerate() {
        let (x, y) = hall_plan.at;
        for (i, t) in hall(n % 3, hall_plan.doors).into_iter().enumerate() {
            // Halls share the templates that are the same.
            let found = templates.iter().position(|o: &Template| *o == t);
            let number = found.unwrap_or_else(|| {
                templates.push(t);
                templates.len() - 1
            });
            chunks[idx(x + i % 4, y + i / 4)] = number as u8;
        }
        let (tx, ty) = ((x * 8) as u16, (y * 8) as u16);
        placed.push(Placed {
            x: tx + if hall_plan.doors.left { 29 } else { 2 },
            y: ty + 14,
            kind: place::STONE,
            arg: n as u8,
        });
        placed.push(Placed {
            x: tx + 16,
            y: ty + 14,
            kind: place::GUARDIAN,
            arg: (n % 3) as u8,
        });
    }
    assert!(templates.len() <= 256, "{} templates", templates.len());
    // The rock beside and over the rooms.
    for y in SURFACE_ROW + 1..CH {
        for x in 0..CW {
            if edges[idx(x, y)] == 0 {
                let right = x + 1 < CW && edges[idx(x + 1, y)] != 0;
                let below = y + 1 < CH && edges[idx(x, y + 1)] != 0;
                chunks[idx(x, y)] = rock_first + u8::from(right) + 2 * u8::from(below);
            }
        }
    }

    // The start: the first room of the lowest region.
    let (sx, sy) = regions[0].way[0];
    // It has no spikes and no water.
    let calm = |n: u8| {
        let mut tiles = templates[n as usize].tiles.iter().flatten();
        !tiles.any(|&t| tile::hurts(t) || t == WATER)
    };
    chunks[idx(sx, sy)] = *by_edges[&edges[idx(sx, sy)]]
        .iter()
        .find(|&&n| calm(n))
        .expect("a calm room");
    let t = &templates[chunks[idx(sx, sy)] as usize].tiles;
    let col = (0..7)
        .find(|&c| t[6][c] == AIR && tile::solid(t[7][c]))
        .expect("room to stand");
    let start = ((sx * 8 + col) as u16, (sy * 8 + 6) as u16);
    placed.push(Placed {
        x: start.0,
        y: start.1,
        kind: place::START,
        arg: 0,
    });
    placed.push(Placed {
        x: (altar_x * 8 + 7) as u16,
        y: (SURFACE_ROW * 8 + 5) as u16,
        kind: place::ALTAR,
        arg: 0,
    });

    // Themes: the region of each chunk row.
    let themes = (0..CH).flat_map(|y| [band(y) as u8; MAP_W / 8]).collect();

    let mut world = World {
        templates,
        chunks,
        edges,
        themes,
        placed,
        enemies: Vec::new(),
        start,
    };
    world.enemies = place_enemies(&world, &regions, &mut rng);
    let n = world.enemies.len();
    assert!((1..=MAX_ENEMIES).contains(&n), "{n} enemies");
    world
}

impl Grid for World {
    fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 {
            return ROCK;
        }
        // Cracked walls count as solid: the way to a stone never needs a bomb.
        self.tile(x as usize, y as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_standard_template_joins_its_openings() {
        let mut rng = Rng::new(7);
        for edges in 1..16u8 {
            for v in 0..VARIANTS {
                let t = standard(edges, v, &mut rng);
                assert!(template_ok(&t.tiles, edges), "edges {edges} variant {v}");
            }
        }
    }

    #[test]
    fn no_wall_of_rock_stands_in_the_open() {
        // ROCK shows only its top. A column of it in the open is invisible,
        // and its foot looks like a hole in the floor.
        let w = generate(SEED);
        let open = |x: usize, y: usize| !tile::solid(w.tile(x, y));
        for y in 1..WH {
            for x in 1..WW - 1 {
                if w.tile(x, y) == ROCK && !open(x, y - 1) {
                    assert!(
                        !(open(x - 1, y) && open(x + 1, y)),
                        "a hidden wall of rock at tile {x}, {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_world_fits_the_template_budget() {
        let w = generate(SEED);
        assert!(w.templates.len() <= 256);
        assert_eq!(w.chunks.len(), CW * CH);
    }

    #[test]
    fn there_is_a_hall_for_each_stone() {
        let w = generate(SEED);
        let stones = w.placed.iter().filter(|p| p.kind == place::STONE).count();
        assert_eq!(stones, HALLS);
    }

    #[test]
    fn the_hero_can_climb_to_every_stone_and_the_altar() {
        let w = generate(SEED);
        let seen = reach(
            &w,
            WW as i32,
            WH as i32,
            (w.start.0 as i32, w.start.1 as i32),
        );
        let near = |x: i32, y: i32| {
            (-2..=2).any(|dx| {
                (-2..=2).any(|dy| {
                    let (xx, yy) = (x + dx, y + dy);
                    xx >= 0
                        && yy >= 0
                        && xx < WW as i32
                        && yy < WH as i32
                        && seen[(yy * WW as i32 + xx) as usize]
                })
            })
        };
        for p in &w.placed {
            if p.kind == place::STONE {
                {
                    let (cx, cy) = (p.x as usize / 8, p.y as usize / 8);
                    let mut pic = String::new();
                    for y in (cy.saturating_sub(1) * 8)..((cy + 2) * 8).min(WH) {
                        for x in (cx.saturating_sub(1) * 8)..((cx + 2) * 8).min(WW) {
                            let t = w.tile(x, y);
                            let ch = if seen[y * WW + x] {
                                '*'
                            } else {
                                b".#=-HS~BG^rdCRAg"[t as usize] as char
                            };
                            pic.push(ch);
                        }
                        pic.push('\n');
                    }
                    assert!(
                        near(p.x as i32, p.y as i32),
                        "{p:?} cannot be reached\n{pic}"
                    );
                }
            }
        }
        // The altar lies behind the gate; the hero must reach the gate.
        let altar = w.placed.iter().find(|p| p.kind == place::ALTAR).unwrap();
        assert!(
            near(altar.x as i32 - 6, altar.y as i32 + 1),
            "the gate cannot be reached"
        );
    }

    fn room(p: &Placed) -> Cell {
        (p.x as usize / 8, p.y as usize / 8)
    }

    #[test]
    fn the_ways_are_short() {
        let w = generate(SEED);
        let start = (w.start.0 as usize / 8, w.start.1 as usize / 8);
        let altar = room(w.placed.iter().find(|p| p.kind == place::ALTAR).unwrap());
        let from_start = distances(&w, start);
        let from_altar = distances(&w, altar);
        let at = |v: &[Option<usize>], (x, y): Cell| v[y * CW + x].expect("a way");
        let way = at(&from_start, altar);
        assert!((60..=140).contains(&way), "{way} rooms from start to altar");
        let mut nearest = usize::MAX;
        for p in w.placed.iter().filter(|p| p.kind == place::STONE) {
            let d = at(&from_start, room(p));
            nearest = nearest.min(d);
            // How far from the shortest way up the stone lies: the rooms of
            // the side way and the four of the hall.
            let aside = (d + at(&from_altar, room(p)) - way).div_ceil(2);
            assert!(aside <= MAX_BRANCH + 4, "{p:?} is {aside} rooms aside");
            println!("stone {}: {d} rooms from the start, {aside} aside", p.arg);
        }
        // Five rooms to the door, and the hall.
        assert!(nearest <= 5 + 4, "{nearest} rooms to the first stone");
        let rooms = w.edges.iter().filter(|&&e| e != 0).count();
        println!("{rooms} rooms, {way} from the start to the altar");
        assert!(
            rooms <= MAX_ROOMS,
            "{rooms} rooms do not fit the game's queue"
        );
    }

    #[test]
    fn the_gate_cannot_be_passed() {
        let w = generate(SEED);
        let (x, y) = (w.start.0 as i32, w.start.1 as i32);
        let seen = reach(&w, WW as i32, WH as i32, (x, y));
        let altar = w.placed.iter().find(|p| p.kind == place::ALTAR).unwrap();
        for y in 0..(SURFACE_ROW + 1) * 8 {
            for x in altar.x as usize - 4..altar.x as usize + 6 {
                assert!(!seen[y * WW + x], "the hero is past the gate at {x}, {y}");
            }
        }
    }

    #[test]
    fn enemies_wait_in_good_places() {
        let w = generate(SEED);
        assert!(w.enemies.len() <= MAX_ENEMIES, "{}", w.enemies.len());
        let start = (w.start.0 as usize / 8, w.start.1 as usize / 8);
        let far = distances(&w, start);
        let mut kinds = [0; 4];
        for e in &w.enemies {
            let (x, y) = (e.x as usize, e.y as usize);
            kinds[e.kind as usize] += 1;
            assert!(!tile::solid(w.tile(x, y)), "{e:?} is in a wall");
            assert!(far[y / 8 * CW + x / 8] > Some(2), "{e:?} is at the start");
            match e.kind {
                enemy::RAT => assert!(tile::solid(w.tile(x, y + 1)), "{e:?}"),
                enemy::SPIDER => assert!(tile::solid(w.tile(x, y - 1)), "{e:?}"),
                _ => {}
            }
        }
        println!("rats, bats, spiders: {:?}", &kinds[1..]);
        assert!(kinds[1..].iter().all(|&n| n >= 10), "{kinds:?}");
    }

    #[test]
    fn a_dead_end_has_a_stone() {
        let w = generate(SEED);
        for y in SURFACE_ROW + 1..CH {
            for x in 0..CW {
                let e = w.edges[y * CW + x];
                let start = (w.start.0 as usize / 8, w.start.1 as usize / 8) == (x, y);
                if e.count_ones() == 1 && !start {
                    panic!("a dead end at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn the_rooms_open_where_the_edges_say() {
        let w = generate(SEED);
        let seen = reach(
            &w,
            WW as i32,
            WH as i32,
            (w.start.0 as i32, w.start.1 as i32),
        );
        for y in SURFACE_ROW + 1..CH {
            for x in 0..CW {
                let any = (0..8).any(|r| (0..8).any(|c| seen[(y * 8 + r) * WW + x * 8 + c]));
                let e = w.edges[y * CW + x];
                let t = &w.templates[w.chunks[y * CW + x] as usize];
                // The hero may not get up to the upper half of a hall.
                if t.flags & F_HALL == 0 || any {
                    assert_eq!(any, e != 0, "the room {x}, {y} with edges {e}");
                }
                if x + 1 < CW && e & R == 0 {
                    for r in 0..8 {
                        assert!(
                            tile::solid(w.tile(x * 8 + 7, y * 8 + r)),
                            "no wall right of {x}, {y}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_start_is_at_the_bottom() {
        let w = generate(SEED);
        assert_eq!(w.start.1 as usize / 8, region_row(REGIONS) - 1);
    }
}
