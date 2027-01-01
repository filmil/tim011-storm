// SPDX-License-Identifier: Apache-2.0

//! The world: chunk templates, the maze of chunks, halls, and what is placed
//! in them.
//!
//! The world is tall: the hero starts at the bottom and climbs to the ruins
//! under the sky. A chunk owns its bottom row, the floor, and its right
//! column, the wall, so floors and walls are one tile thick.

use crate::art::tile::{self, *};
use std::collections::{HashMap, VecDeque};

/// Chunks across and down.
pub const CW: usize = 64;
pub const CH: usize = 64;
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

/// The number of halls, one for each thunder stone.
pub const HALLS: usize = 12;

/// No spawn point.
pub const NONE: u8 = 0xff;

/// Kinds of things placed by the generator.
pub mod place {
    pub const STONE: u8 = 1;
    pub const GUARDIAN: u8 = 2;
    pub const WEAPON: u8 = 3;
    pub const ALTAR: u8 = 4;
    pub const START: u8 = 5;
}

/// A small deterministic random number generator (xorshift).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.max(1))
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// A number below `n`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

pub type Tiles = [[u8; 8]; 8];

/// One chunk template.
#[derive(Clone)]
pub struct Template {
    pub tiles: Tiles,
    /// Spawn points: row * 8 + column, with the size class in bits 6 and 7.
    pub spawn: [u8; 2],
    /// Where a small item may lie.
    pub item: u8,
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

pub struct World {
    pub templates: Vec<Template>,
    /// The template of each chunk, row by row.
    pub chunks: Vec<u8>,
    /// The theme of each chunk row and group of eight chunk columns.
    pub themes: Vec<u8>,
    pub placed: Vec<Placed>,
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
        self.themes[(y / 8) * (CW / 8) + x / 64] as usize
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

/// The places the hero can reach in one move from (x, y).
fn moves(g: &impl Grid, x: i32, y: i32, height: i32, out: &mut Vec<(i32, i32)>) {
    out.clear();
    let here = g.at(x, y);
    for dx in [-1, 1] {
        if let Some(p) = fall(g, x + dx, y, height) {
            out.push(p);
        }
    }
    // Down a ladder or a rope.
    if (tile::climb(here) || tile::climb(g.at(x, y + 1))) && free(g, x, y + 1) {
        out.push(fall(g, x, y + 1, height).unwrap_or((x, y + 1)));
    }
    // Up a ladder or a rope.
    if tile::climb(here) && free(g, x, y - 1) {
        out.push((x, y - 1));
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
                    if let Some(p) = fall(g, x + dir * across, y - up, height) {
                        out.push(p);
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
        for &(nx, ny) in &next {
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
    for c in 0..7 {
        if t[0][c] == AIR && rng.chance(15) {
            set_if_free(t, &keep, 0, c, if rng.chance(50) { DECOR1 } else { DECOR2 });
        }
    }
}

/// Picks spawn points and an item spot, among the places the hero can reach
/// from the openings of the chunk.
fn points(t: &Tiles, edges: u8, rng: &mut Rng) -> ([u8; 2], u8) {
    let g = TemplateGrid(t, edges);
    let mut seen = [false; 64];
    for e in [L, R, U, D] {
        if edges & e != 0 {
            for (i, s) in reach(&g, 8, 8, entry(e)).into_iter().enumerate() {
                seen[i] |= s;
            }
        }
    }
    let mut stands = Vec::new();
    for r in 0..7i32 {
        for c in 0..7i32 {
            let reached = seen[(r * 8 + c) as usize];
            if reached && free(&g, c, r) && tile::solid(g.at(c, r + 1)) && !tile::climb(g.at(c, r))
            {
                // Size class: how much room there is above.
                let mut up = 0;
                while up < 4 && free(&g, c, r - up) {
                    up += 1;
                }
                let class = match up {
                    0..=1 => 0u8,
                    2 => 1,
                    _ => 2,
                };
                stands.push(((r * 8 + c) as u8) | class << 6);
            }
        }
    }
    let mut spawn = [NONE; 2];
    let mut item = NONE;
    if !stands.is_empty() {
        spawn[0] = stands[rng.below(stands.len())];
        if stands.len() > 3 && rng.chance(40) {
            spawn[1] = stands[rng.below(stands.len())];
        }
        item = stands[rng.below(stands.len())] & 0x3f;
        // A reachable spot on a ledge is better.
        for r in 0..6usize {
            for c in 0..7usize {
                if seen[r * 8 + c] && t[r][c] == AIR && t[r + 1][c] == PLAT && rng.chance(60) {
                    item = (r * 8 + c) as u8;
                }
            }
        }
    }
    (spawn, item)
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
            let (spawn, item) = points(&t, edges, rng);
            return Template {
                tiles: t,
                spawn,
                item,
                flags: 0,
            };
        }
    }
    let t = bare(edges, rope);
    assert!(template_ok(&t, edges), "bare template {edges} fails");
    let (spawn, item) = points(&t, edges, rng);
    Template {
        tiles: t,
        spawn,
        item,
        flags: 0,
    }
}

fn open_air() -> Template {
    Template {
        tiles: [[AIR; 8]; 8],
        spawn: [NONE; 2],
        item: NONE,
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
            t[6][2] = DECOR2;
            t[6][5] = DECOR2;
        }
        4 => {
            t[6][4] = WALL;
            t[5][4] = DECOR1;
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
    let (spawn, item) = points(&t, L | R, rng);
    Template {
        tiles: t,
        spawn,
        item,
        flags: F_SURFACE,
    }
}

/// A hall of 4 by 2 chunks, cut into its eight templates. It joins the maze
/// through doors at the bottom of both sides.
fn hall(design: usize) -> Vec<Template> {
    let mut big = [[AIR; 32]; 16];
    big[15] = [ROCK; 32];
    for (r, row) in big.iter_mut().enumerate() {
        // The hall's own right wall; the left wall is its neighbor's.
        if r < 8 {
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
        }
        1 => {
            for c in 13..18 {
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
            big[14][4] = WALL;
            big[14][27] = WALL;
        }
    }
    let mut out = Vec::new();
    for cy in 0..2 {
        for cx in 0..4 {
            let mut t = [[AIR; 8]; 8];
            for (r, row) in t.iter_mut().enumerate() {
                for (c, v) in row.iter_mut().enumerate() {
                    *v = big[cy * 8 + r][cx * 8 + c];
                }
            }
            out.push(Template {
                tiles: t,
                spawn: [NONE; 2],
                item: NONE,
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
            spawn: [NONE; 2],
            item: NONE,
            flags: F_SURFACE,
        })
        .collect()
}

// ----------------------------------------------------------------------
// The world.

struct DisjointSet(Vec<usize>);

impl DisjointSet {
    fn find(&mut self, a: usize) -> usize {
        let mut a = a;
        while self.0[a] != a {
            self.0[a] = self.0[self.0[a]];
            a = self.0[a];
        }
        a
    }
    fn join(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        self.0[a] = b;
        true
    }
}

/// The theme band of a chunk row: ruins, catacombs, cisterns, mines.
pub fn band(cy: usize) -> usize {
    match cy {
        0..=17 => 0,
        18..=32 => 1,
        33..=47 => 2,
        _ => 3,
    }
}

/// Builds the world from a seed.
pub fn generate(seed: u64) -> World {
    let mut rng = Rng::new(seed);
    let mut templates = Vec::new();

    // 0: solid rock, 1: open air.
    templates.push(Template {
        tiles: [[ROCK; 8]; 8],
        spawn: [NONE; 2],
        item: NONE,
        flags: 0,
    });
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
    let mut halls = Vec::new();
    for design in 0..3 {
        halls.push(templates.len() as u8);
        templates.extend(hall(design));
    }
    let altar_first = templates.len() as u8;
    templates.extend(altar());
    assert!(templates.len() <= 256, "{} templates", templates.len());

    // Twelve halls of 4 by 2 chunks, spread over the height.
    let mut hall_at = Vec::new();
    for row in 0..4 {
        for col in 0..3 {
            let x = 3 + col * 21 + rng.below(12);
            let y = 6 + row * 14 + rng.below(8);
            hall_at.push((x, y));
        }
    }
    assert_eq!(hall_at.len(), HALLS);
    let idx = |x: usize, y: usize| y * CW + x;
    let mut in_hall = vec![false; CW * CH];
    for &(x, y) in &hall_at {
        for dy in 0..2 {
            for dx in 0..4 {
                in_hall[idx(x + dx, y + dy)] = true;
            }
        }
    }

    // The maze over the underground chunks.
    let first_row = SURFACE_ROW + 1;
    let mut edges = vec![0u8; CW * CH];
    let mut candidates = Vec::new();
    for y in first_row..CH {
        for x in 0..CW {
            if in_hall[idx(x, y)] {
                continue;
            }
            if x + 1 < CW && !in_hall[idx(x + 1, y)] {
                candidates.push((rng.below(1000), idx(x, y), idx(x + 1, y), true));
            }
            if y + 1 < CH && !in_hall[idx(x, y + 1)] {
                candidates.push((rng.below(1000) + 250, idx(x, y), idx(x, y + 1), false));
            }
        }
    }
    candidates.sort();
    let mut sets = DisjointSet((0..CW * CH).collect());
    let mut unused = Vec::new();
    for &(_, a, b, across) in &candidates {
        if sets.join(a, b) {
            link(&mut edges, a, b, across);
        } else {
            unused.push((a, b, across));
        }
    }
    // Loops, so the way back is not always the way in.
    for &(a, b, across) in &unused {
        if rng.chance(12) {
            link(&mut edges, a, b, across);
        }
    }
    // Hall doors.
    for &(x, y) in &hall_at {
        edges[idx(x - 1, y + 1)] |= R;
        edges[idx(x + 4, y + 1)] |= L;
    }
    // Shafts up to the surface.
    let mut shafts: Vec<usize> = (0..6).map(|i| 3 + i * 10 + rng.below(6)).collect();
    shafts.sort();
    shafts.dedup();
    for &x in &shafts {
        edges[idx(x, first_row)] |= U;
    }

    // Choose the templates.
    let mut chunks = vec![0u8; CW * CH];
    for x in 0..CW {
        for y in 0..SKY_ROWS {
            chunks[idx(x, y)] = 1;
        }
        chunks[idx(x, SURFACE_ROW)] = if shafts.contains(&x) {
            surface_down[rng.below(surface_down.len())]
        } else {
            surface_plain[rng.below(surface_plain.len())]
        };
    }
    let altar_x = CW / 2 - 1;
    chunks[idx(altar_x, SURFACE_ROW)] = altar_first;
    chunks[idx(altar_x + 1, SURFACE_ROW)] = altar_first + 1;
    for y in first_row..CH {
        for x in 0..CW {
            let i = idx(x, y);
            if in_hall[i] {
                continue;
            }
            let e = edges[i];
            chunks[i] = if e == 0 {
                0
            } else {
                let list = &by_edges[&e];
                list[rng.below(list.len())]
            };
        }
    }
    let mut placed = Vec::new();
    for (n, &(x, y)) in hall_at.iter().enumerate() {
        let first = halls[n % halls.len()];
        for dy in 0..2 {
            for dx in 0..4 {
                chunks[idx(x + dx, y + dy)] = first + (dy * 4 + dx) as u8;
            }
        }
        let tx = (x * 8) as u16;
        let ty = (y * 8) as u16;
        placed.push(Placed {
            x: tx + 12,
            y: ty + 14,
            kind: place::GUARDIAN,
            arg: (n % 3) as u8,
        });
        placed.push(Placed {
            x: tx + 28,
            y: ty + 14,
            kind: place::STONE,
            arg: n as u8,
        });
    }
    // The start: the bottom row, in the middle.
    let sx = (0..CW)
        .map(|d| {
            if d % 2 == 0 {
                CW / 2 + d / 2
            } else {
                CW / 2 - 1 - d / 2
            }
        })
        .find(|&x| chunks[idx(x, CH - 1)] != 0 && !in_hall[idx(x, CH - 1)])
        .expect("a start chunk");
    let t = &templates[chunks[idx(sx, CH - 1)] as usize].tiles;
    let col = (0..7).find(|&c| t[6][c] == AIR).expect("room to stand");
    let start = ((sx * 8 + col) as u16, (WH - 2) as u16);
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

    // Themes: bands by height, with some mixing at the edges.
    let mut themes = vec![0u8; CH * (CW / 8)];
    for y in 0..CH {
        for gx in 0..CW / 8 {
            let mut b = band(y);
            if y > SURFACE_ROW && rng.chance(12) {
                b = band((y + 4).min(CH - 1)).max(band(y.saturating_sub(4)));
            }
            themes[y * (CW / 8) + gx] = b as u8;
        }
    }

    let mut world = World {
        templates,
        chunks,
        themes,
        placed,
        start,
    };
    place_weapons(&mut world, &mut rng);
    world
}

fn link(edges: &mut [u8], a: usize, b: usize, across: bool) {
    if across {
        edges[a] |= R;
        edges[b] |= L;
    } else {
        edges[a] |= D;
        edges[b] |= U;
    }
}

/// The number of weapons; weapon 0, the knife, is carried from the start.
pub const WEAPONS: usize = 13;

/// Weapons lie on item spots. The hero meets the simple ones first, low
/// down, and the strong ones higher up.
fn place_weapons(world: &mut World, rng: &mut Rng) {
    let mut n = 0;
    let mut tries = 0;
    while n < 48 && tries < 100_000 {
        tries += 1;
        let weapon = 1 + n % (WEAPONS - 1);
        let from_bottom = (weapon * (CH - 6)) / WEAPONS;
        let cy = (CH - 1)
            .saturating_sub(from_bottom + rng.below(8))
            .max(SURFACE_ROW + 1);
        let cx = rng.below(CW);
        let t = &world.templates[world.chunks[cy * CW + cx] as usize];
        if t.flags != 0 || t.item == NONE {
            continue;
        }
        let (r, c) = ((t.item >> 3) as usize, (t.item & 7) as usize);
        let x = (cx * 8 + c) as u16;
        let y = (cy * 8 + r) as u16;
        if world
            .placed
            .iter()
            .any(|p| p.x / 8 == x / 8 && p.y / 8 == y / 8)
        {
            continue;
        }
        world.placed.push(Placed {
            x,
            y,
            kind: place::WEAPON,
            arg: weapon as u8,
        });
        n += 1;
    }
    world.placed.sort_by_key(|p| (p.y, p.x));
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
        let w = generate(2027);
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
        let w = generate(2027);
        assert!(w.templates.len() <= 256);
        assert_eq!(w.chunks.len(), CW * CH);
    }

    #[test]
    fn there_is_a_hall_for_each_stone() {
        let w = generate(2027);
        let stones = w.placed.iter().filter(|p| p.kind == place::STONE).count();
        assert_eq!(stones, HALLS);
    }

    #[test]
    fn the_hero_can_climb_to_every_stone_and_the_altar() {
        let w = generate(2027);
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
            if p.kind == place::STONE || p.kind == place::WEAPON {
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
        let count = seen.iter().filter(|&&s| s).count();
        assert!(count > 40_000, "only {count} places can be reached");
    }

    #[test]
    fn the_start_is_at_the_bottom() {
        let w = generate(2027);
        assert!(w.start.1 as usize > WH - 8);
    }
}

#[cfg(test)]
mod debug {
    use super::*;

    #[test]
    #[ignore]
    fn print_reached_chunks() {
        let w = generate(2027);
        let seen = reach(
            &w,
            WW as i32,
            WH as i32,
            (w.start.0 as i32, w.start.1 as i32),
        );
        let mut out = String::new();
        for cy in 0..CH {
            for cx in 0..CW {
                let any = (0..8).any(|y| (0..8).any(|x| seen[(cy * 8 + y) * WW + cx * 8 + x]));
                let t = &w.templates[w.chunks[cy * CW + cx] as usize];
                out.push(if any {
                    '*'
                } else if t.flags & F_HALL != 0 {
                    'h'
                } else {
                    '.'
                });
            }
            out.push('\n');
        }
        let (cx, cy) = (w.start.0 as usize / 8, w.start.1 as usize / 8);
        for y in (cy - 1) * 8..(cy + 1) * 8 {
            let mut line = String::new();
            for x in (cx - 1) * 8..(cx + 2) * 8 {
                let t = w.tile(x, y);
                line.push(if seen[y * WW + x] {
                    '*'
                } else {
                    b".#=-HS~BG^rdCRAg"[t as usize] as char
                });
            }
            out.push_str(&line);
            out.push('\n');
        }
        println!("start {:?}\n{out}", w.start);
    }
}
