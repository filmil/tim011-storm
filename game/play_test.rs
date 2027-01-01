// SPDX-License-Identifier: Apache-2.0

//! Plays the game on the harness and checks how the hero moves.
//!
//! The places come from the world as the generator makes it: the hero
//! starts at x 2050, and a ladder at x 2072 to 2079 leads up through a floor
//! whose top is at row 4024.

use harness::{symbols, Runner};
use std::collections::HashMap;
use std::env;
use std::fs;

const RIGHT: u8 = 1;
const LEFT: u8 = 2;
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
fn up_near_a_ladder_moves_onto_it() {
    let mut g = Game::start();
    g.hold(RIGHT, 14);
    let (x, _) = g.hero();
    assert!(x < 2070, "x {x}: too near the ladder for this test");
    g.hold(UP, 20);
    let (x, y) = g.hero();
    assert_eq!(x, 2074, "not in the middle of the ladder");
    assert!(y < 4080, "y {y}: not climbing");
}

#[test]
fn a_jump_keeps_going_when_the_arrow_stops() {
    let mut g = Game::start();
    // A key taps left; the jump key stops its repeats.
    for _ in 0..3 {
        g.r.keys.push_back(b'A');
        g.r.frames(4);
    }
    let (x0, _) = g.hero();
    g.hold(JUMP, 4);
    g.r.frames(24);
    let (x1, y1) = g.hero();
    assert!(y1 < 4080, "still in the air");
    assert!(x0 - x1 >= 20, "moved only {} pixels in the air", x0 - x1);
}

#[test]
fn a_ladder_in_a_floor_holds_the_hero() {
    let mut g = Game::start();
    g.hold(RIGHT, 20);
    g.hold(UP, 170);
    g.hold(RIGHT, 16);
    assert_eq!(g.hero().1, 4016, "not on the floor beside the ladder");
    g.hold(LEFT, 48);
    let (x, y) = g.hero();
    assert!(x < 2068, "x {x}: did not cross the ladder");
    assert_eq!(y, 4016, "fell through the ladder");
}
