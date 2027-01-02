// SPDX-License-Identifier: Apache-2.0

//! Plays the game on the harness and checks how the hero moves.
//!
//! The places come from the world as the generator makes it.

use harness::{symbols, Runner};
use oluja_world::art::tile;
use oluja_world::world::{self, World, WH, WW};
use std::collections::HashMap;
use std::env;
use std::fs;

const RIGHT: u8 = 1;
const UP: u8 = 8;
const JUMP: u8 = 16;

struct Game {
    r: Runner,
    syms: HashMap<String, u16>,
}

impl Game {
    /// Starts the game and leaves its help.
    fn start() -> Game {
        let program = fs::read(env::var("GAME").unwrap()).unwrap();
        let syms = symbols(&fs::read_to_string(env::var("MAP").unwrap()).unwrap());
        let mut g = Game {
            r: Runner::new(&program),
            syms,
        };
        g.r.frames(100);
        g.r.keys.push_back(b'Q');
        g.r.frames(20);
        g
    }

    fn word(&self, name: &str) -> u16 {
        self.r.peek16(self.syms[name])
    }

    fn hero(&self) -> (u16, u16) {
        (self.word("hero_x"), self.word("hero_y"))
    }

    /// Puts the hero on the floor of tile row `y`, at pixel `x`, and the
    /// camera with it.
    fn put(&mut self, x: usize, y: usize) {
        let at = [
            ("hero_x", x),
            ("hero_y", y * 8),
            ("cam_x", x.saturating_sub(256) / 4 * 4),
            ("cam_y", (y * 8).saturating_sub(116)),
        ];
        for (name, v) in at {
            let a = self.syms[name] as usize;
            self.r.board.ram[a..a + 2].copy_from_slice(&(v as u16).to_le_bytes());
        }
        self.r.frames(40);
        assert_eq!(self.hero(), (x as u16, y as u16 * 8), "not put there");
    }

    /// Holds the joystick for some 50 Hz frames.
    fn hold(&mut self, joystick: u8, frames: u64) {
        self.r.board.joystick = joystick;
        self.r.frames(frames);
        self.r.board.joystick = 0;
    }
}

#[test]
fn the_help_comes_first() {
    let program = fs::read(env::var("GAME").unwrap()).unwrap();
    let syms = symbols(&fs::read_to_string(env::var("MAP").unwrap()).unwrap());
    let mut r = Runner::new(&program);
    r.frames(100);
    assert_eq!(r.peek16(syms["frame"]), 0, "the game runs under the help");
    assert!(r.picture()[..40 * 512].iter().any(|&p| p != 0), "no help");
    r.keys.push_back(b'Q');
    r.frames(40);
    assert!(r.peek16(syms["frame"]) > 0, "a key does not start the game");
}

#[test]
fn the_help_says_which_version_this_is() {
    let version = fs::read_to_string(env::var("VERSION").unwrap()).unwrap();
    let want = match version.as_str() {
        "" => "NOT A RELEASE\0".to_string(),
        v => format!("VERSION {v}\0"),
    };
    let program = fs::read(env::var("GAME").unwrap()).unwrap();
    assert!(
        program.windows(want.len()).any(|w| w == want.as_bytes()),
        "the program does not have {want:?}"
    );
    let mut r = Runner::new(&program);
    r.frames(100);
    // It is in the last text row.
    assert!(r.picture()[248 * 512..].iter().any(|&p| p != 0));
}

/// Finds a place by a picture of tiles: `.` is open air, `#` stops the hero,
/// `H` can be climbed, and `?` is anything. Gives the tile of the picture's
/// top left.
fn find(w: &World, picture: &[&str]) -> (usize, usize) {
    let fits = |x: usize, y: usize| {
        picture.iter().enumerate().all(|(r, row)| {
            row.chars().enumerate().all(|(c, want)| {
                let t = w.tile(x + c, y + r);
                match want {
                    '.' => t == tile::AIR,
                    '#' => tile::solid(t),
                    'H' => tile::climb(t),
                    _ => true,
                }
            })
        })
    };
    (32..WH - picture.len())
        .flat_map(|y| (0..WW - picture[0].len()).map(move |x| (x, y)))
        .find(|&(x, y)| fits(x, y))
        .expect("a place like the picture")
}

#[test]
fn up_near_a_ladder_moves_onto_it() {
    let w = world::generate(world::SEED);
    let (x, y) = find(&w, &["??H", "..H", "..H", "###"]);
    let mut g = Game::start();
    let middle = (x + 2) * 8 + 2;
    g.put(middle - 4, y + 2);
    g.hold(UP, 12);
    let (hx, hy) = g.hero();
    assert_eq!(hx as usize, middle, "not in the middle of the ladder");
    assert!((hy as usize) < (y + 2) * 8, "y {hy}: not climbing");
    // Two pixels in a game frame, which is two 50 Hz frames.
    g.hold(UP, 8);
    let up = hy - g.hero().1;
    assert!((6..=10).contains(&up), "climbed {up} pixels in 4 frames");
}

#[test]
fn a_jump_keeps_going_when_the_arrow_stops() {
    let mut g = Game::start();
    // A key taps left; the jump key stops its repeats.
    for _ in 0..3 {
        g.r.keys.push_back(b'A');
        g.r.frames(4);
    }
    let (x0, y0) = g.hero();
    g.hold(JUMP, 4);
    g.r.frames(24);
    let (x1, y1) = g.hero();
    assert!(y1 < y0, "not in the air any more");
    assert!(x0 - x1 >= 20, "moved only {} pixels in the air", x0 - x1);
}

#[test]
fn a_ladder_in_a_floor_holds_the_hero() {
    let w = world::generate(world::SEED);
    let (x, y) = find(&w, &["...?...", "###H###", "???H???"]);
    let mut g = Game::start();
    g.put((x + 1) * 8, y);
    g.hold(RIGHT, 40);
    let (hx, hy) = g.hero();
    assert!(
        hx as usize > (x + 4) * 8,
        "x {hx}: did not cross the ladder"
    );
    assert_eq!(hy as usize, y * 8, "fell through the ladder");
}

#[test]
fn the_floor_under_a_block_keeps_its_edge() {
    let w = world::generate(world::SEED);
    let (x, y) = find(&w, &["....", "..#.", "####"]);
    let mut g = Game::start();
    g.put((x + 1) * 8, y + 1);
    let (cx, cy) = (g.word("cam_x") as usize, g.word("cam_y") as usize);
    let p = g.r.picture();
    let row = &p[((y + 2) * 8 - cy) * 512..][..512];
    // The top of the floor, beside the block and under it.
    for x in [(x + 1) * 8, (x + 2) * 8] {
        let tile = &row[x - cx..x - cx + 8];
        assert!(tile.contains(&3), "no floor edge at x {x}: {tile:?}");
    }
}

/// Walks into a block with key repeats, then jumps: the jump key stops the
/// repeats of the arrow key.
fn over_a_block(picture: &[&str]) {
    let w = world::generate(world::SEED);
    let (x, y) = find(&w, picture);
    let floor = y + picture.len() - 2;
    let block = (x + 3) * 8;
    let mut g = Game::start();
    g.put(block - 12, floor);
    for _ in 0..6 {
        g.r.keys.push_back(b'D');
        g.r.frames(3);
    }
    assert_eq!(g.hero().0 as usize, block - 4, "did not walk up to it");
    g.hold(JUMP, 4);
    g.r.frames(60);
    let (hx, hy) = g.hero();
    assert!(hx as usize >= block, "x {hx}: did not get on the block");
    assert!(hy as usize <= floor * 8, "under the floor");
}

#[test]
fn the_hero_jumps_over_a_block() {
    over_a_block(&["......", "......", "......", "...#..", "######"]);
}

#[test]
fn the_hero_jumps_over_a_block_two_tiles_high() {
    over_a_block(&["....??", "....??", "...#??", "...#??", "####??"]);
}

#[test]
fn the_arrow_keys_move_the_hero() {
    // The arrow keys of the TIM-011 send C1h up, C2h down, C3h right and
    // C4h left.
    let mut g = Game::start();
    let (x0, _) = g.hero();
    for _ in 0..6 {
        g.r.keys.push_back(0xc3);
        g.r.frames(3);
    }
    g.r.frames(10);
    let (x1, _) = g.hero();
    assert!(x1 > x0, "right: x {x0} to {x1}");
    for _ in 0..12 {
        g.r.keys.push_back(0xc4);
        g.r.frames(3);
    }
    g.r.frames(10);
    let (x2, _) = g.hero();
    assert!(x2 < x1, "left: x {x1} to {x2}");
}

/// The bytes of a tile on the screen, at its place in the world.
fn on_screen(g: &Game, (x, y): (usize, usize)) -> Vec<u8> {
    let (cx, cy) = (g.word("cam_x") as usize, g.word("cam_y") as usize);
    let p = g.r.picture();
    (0..8)
        .flat_map(|r| p[(y * 8 + r - cy) * 512 + x * 8 - cx..][..8].to_vec())
        .collect()
}

#[test]
fn a_torch_stays_lit_behind_the_hero() {
    let w = world::generate(world::SEED);
    // A torch, and a room beside it to walk away to.
    let torch = (world::SURFACE_ROW * 8 + 8..WH)
        .flat_map(|y| (16..WW - 24).map(move |x| (x, y)))
        .find(|&(x, y)| {
            let floor = |x| tile::solid(w.tile(x, y / 8 * 8 + 7));
            w.tile(x, y) == tile::TORCH
                && (x..x + 16).all(|x| floor(x) && w.tile(x, y / 8 * 8 + 6) == tile::AIR)
        })
        .expect("a torch");
    let stand = torch.1 / 8 * 8 + 6;
    let mut g = Game::start();
    // From the next room it is dark: the hero was not there.
    let beside = (torch.0 + 15) * 8;
    g.put(beside, stand);
    assert!(on_screen(&g, torch).iter().all(|&p| p == 0), "lit too soon");
    g.put(torch.0 * 8, stand);
    g.put(beside, stand);
    let lit = on_screen(&g, torch);
    assert!(lit.contains(&3), "the torch is dark");
    // The camera moves, and nothing stays behind at the old place.
    g.hold(RIGHT, 30);
    assert_eq!(on_screen(&g, torch), lit, "not there after a scroll");
    let (cx, cy) = (g.word("cam_x") as usize, g.word("cam_y") as usize);
    let p = g.r.picture();
    for x in cx..torch.0 * 8 + 64 {
        for y in torch.1 * 8..torch.1 * 8 + 8 {
            let here = (torch.0 * 8..torch.0 * 8 + 8).contains(&x);
            let other = w.tile(x / 8, y / 8) == tile::TORCH;
            let level = p[(y - cy) * 512 + x - cx];
            assert!(here || other || level == 0, "left behind at {x}, {y}");
        }
    }
}

#[test]
fn a_torch_does_not_cover_the_hero() {
    let w = world::generate(world::SEED);
    let (x, y) = (24..WH)
        .flat_map(|y| (16..WW - 24).map(move |x| (x, y)))
        .find(|&(x, y)| {
            w.tile(x, y) == tile::TORCH
                && y % 8 == 3
                && (1..=3).all(|d| w.tile(x, y + d) == tile::AIR)
                && w.tile(x, y - 1) == tile::AIR
                && w.tile(x, y - 2) == tile::AIR
                && tile::solid(w.tile(x, y + 4))
        })
        .expect("a torch over a floor");
    let mut g = Game::start();
    g.put(x * 8 + 2, y + 3);
    // The hero falls past the torch. In the air its arms are four bright
    // pixels, three rows under its top. They must show in every frame in
    // which they pass the torch, looked at when the frame is done.
    let a = g.syms["hero_y"] as usize;
    g.r.board.ram[a..a + 2].copy_from_slice(&(y as u16 * 8 - 8).to_le_bytes());
    let mut passed = 0;
    for _ in 0..16 {
        let frame = g.word("frame");
        while g.word("frame") == frame {
            g.r.run(500);
        }
        let (hx, hy) = (g.hero().0 as usize, g.hero().1 as usize);
        let (cx, cy) = (g.word("cam_x") as usize, g.word("cam_y") as usize);
        if (y * 8..y * 8 + 8).contains(&(hy + 3)) {
            let arms = &g.r.picture()[(hy + 3 - cy) * 512 + hx - cx..][..4];
            assert_eq!(arms, [3; 4], "the torch covers the hero at {hy}");
            passed += 1;
        }
    }
    assert!(passed >= 2, "the hero did not pass the torch");
}

#[test]
fn the_closed_gate_stops_the_hero() {
    let w = world::generate(world::SEED);
    let altar = w
        .placed
        .iter()
        .find(|p| p.kind == world::place::ALTAR)
        .unwrap();
    let y = world::SURFACE_ROW * 8 + 6;
    let gate = (0..altar.x as usize)
        .rev()
        .find(|&x| w.tile(x, y) == tile::GATE)
        .expect("a gate");
    let mut g = Game::start();
    g.put((gate - 2) * 8, y);
    g.hold(RIGHT, 60);
    assert_eq!(g.hero().0 as usize, gate * 8 - 4, "not stopped by the gate");
    // Open, it lets the hero to the altar, and that is the end.
    let a = g.syms["gate_open"] as usize;
    g.r.board.ram[a] = 1;
    g.hold(RIGHT, 40);
    assert_eq!(g.r.peek(g.syms["won"]), 1, "the altar is not the end");
}
