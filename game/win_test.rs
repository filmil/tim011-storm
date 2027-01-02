// SPDX-License-Identifier: Apache-2.0

//! Wins the game on the harness: a player that knows the world walks, climbs
//! and jumps to every stone and then to the altar, with the joystick, in the
//! real program.

use harness::{png, symbols, Runner, FRAME};
use oluja_world::art::tile;
use oluja_world::world::{self, moves, place, Grid, How, Move, World, WH, WW};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::env;
use std::fs;

const RIGHT: u8 = 1;
const LEFT: u8 = 2;
const DOWN: u8 = 4;
const UP: u8 = 8;
const JUMP: u8 = 16;

/// States of the hero, in hero.s: in the air, and on a ladder or a rope.
const ST_AIR: u8 = 1;
const ST_CLIMB: u8 = 2;

/// The world with the gate open or closed.
struct Now<'a>(&'a World, bool);

impl Grid for Now<'_> {
    fn at(&self, x: i32, y: i32) -> u8 {
        match self.0.at(x, y) {
            tile::GATE if self.1 => tile::AIR,
            t => t,
        }
    }
}

type Tile = (i32, i32);

/// The moves that the player tries from a place: it does not jump off a
/// ladder or a rope.
fn tries(g: &impl Grid, (x, y): Tile, out: &mut Vec<Move>) {
    moves(g, x, y, WH as i32, out);
    if tile::climb(g.at(x, y)) && !tile::solid(g.at(x, y + 1)) {
        out.retain(|m| m.2 != How::Jump);
    }
}

/// For each place, the cost to come to the goal from it, over the moves.
fn costs(g: &impl Grid, goal: Tile, bad: &HashMap<(Tile, Tile), u32>) -> HashMap<Tile, u32> {
    let mut back: HashMap<Tile, Vec<(Tile, u32)>> = HashMap::new();
    let mut out = Vec::new();
    for y in 0..WH as i32 {
        for x in 0..WW as i32 {
            if tile::solid(g.at(x, y)) {
                continue;
            }
            tries(g, (x, y), &mut out);
            for &(nx, ny, how) in &out {
                let extra = bad.get(&((x, y), (nx, ny))).copied().unwrap_or(0);
                back.entry((nx, ny))
                    .or_default()
                    .push(((x, y), price(how) + extra));
            }
        }
    }
    let mut best = HashMap::from([(goal, 0)]);
    let mut heap = BinaryHeap::from([Reverse((0u32, goal))]);
    while let Some(Reverse((d, at))) = heap.pop() {
        if best[&at] < d {
            continue;
        }
        for &(from, p) in back.get(&at).into_iter().flatten() {
            let d = d + p;
            if best.get(&from).is_none_or(|&b| d < b) {
                best.insert(from, d);
                heap.push(Reverse((d, from)));
            }
        }
    }
    best
}

fn price(how: How) -> u32 {
    match how {
        How::Walk | How::Climb => 2,
        How::Jump => 9,
    }
}

struct Player {
    r: Runner,
    syms: HashMap<String, u16>,
    frames: u32,
    /// Frames without a lightning picture, and those that took too long.
    dark: u32,
    slow: u32,
    /// Clock states of the dark frames: in all, and the longest.
    states: u64,
    longest: u64,
    /// Hearts lost on the way.
    lost: u32,
}

impl Player {
    fn start() -> Player {
        let program = fs::read(env::var("GAME").unwrap()).unwrap();
        let syms = symbols(&fs::read_to_string(env::var("MAP").unwrap()).unwrap());
        let mut r = Runner::new(&program);
        r.frames(100);
        r.keys.push_back(b'Q');
        r.frames(20);
        // No waiting for the end of the 40 ms: the test takes less time.
        const RET: u8 = 0xc9;
        r.board.ram[syms["frame_wait"] as usize] = RET;
        Player {
            r,
            syms,
            frames: 0,
            dark: 0,
            slow: 0,
            states: 0,
            longest: 0,
            lost: 0,
        }
    }

    fn byte(&self, name: &str) -> u8 {
        self.r.peek(self.syms[name])
    }

    fn word(&self, name: &str) -> i32 {
        i32::from(self.r.peek16(self.syms[name]))
    }

    /// One frame of the game with the joystick held.
    fn tick(&mut self, joystick: u8) {
        self.r.board.joystick = joystick;
        let frame = self.word("frame");
        let begin = self.r.cycles;
        let hp = self.byte("hero_hp");
        for _ in 0..10_000 {
            self.r.run(1000);
            if self.word("frame") != frame || self.byte("won") != 0 {
                self.frames += 1;
                self.lost += u32::from(self.byte("hero_hp") < hp);
                if self.byte("flash_on") == 0 {
                    self.dark += 1;
                    // The game waits for the end of a shorter frame.
                    let took = (self.r.cycles - begin).max(FRAME * 2);
                    self.slow += u32::from(took > FRAME * 2);
                    self.states += took;
                    self.longest = self.longest.max(took);
                }
                return;
            }
        }
        panic!("the game stands still");
    }

    /// The tile of the middle of the hero.
    fn tile(&self) -> Tile {
        ((self.word("hero_x") + 2) / 8, (self.word("hero_y") + 4) / 8)
    }

    /// Waits until the hero stands or climbs.
    fn settle(&mut self) {
        for _ in 0..100 {
            if self.byte("hero_state") != ST_AIR {
                return;
            }
            self.tick(0);
        }
        panic!("the hero falls forever");
    }

    /// Makes one move. It may end somewhere else: the player then plans
    /// anew from there.
    fn go(&mut self, (nx, ny, how): Move) {
        let (x, y) = self.tile();
        let want_x = nx * 8 + 2;
        let toward = |p: &Player| match want_x - p.word("hero_x") {
            d if d > 1 => RIGHT,
            d if d < -1 => LEFT,
            _ => 0,
        };
        match how {
            How::Climb => {
                let key = if ny < y { UP } else { DOWN };
                for _ in 0..40 {
                    self.tick(key);
                    let at = self.word("hero_y");
                    if (key == UP && at <= ny * 8) || (key == DOWN && at >= ny * 8) {
                        break;
                    }
                }
            }
            How::Walk => {
                for _ in 0..12 {
                    let key = toward(self);
                    if key == 0 || self.byte("hero_state") == ST_AIR {
                        break;
                    }
                    self.tick(key);
                }
            }
            How::Jump => {
                let side = match nx - x {
                    0 => 0,
                    d if d > 0 => RIGHT,
                    _ => LEFT,
                };
                if self.byte("hero_state") == ST_CLIMB {
                    self.tick(side);
                }
                self.tick(JUMP);
                for _ in 0..40 {
                    let key = toward(self);
                    self.tick(key);
                    if self.byte("hero_state") != ST_AIR {
                        break;
                    }
                }
            }
        }
        self.settle();
    }

    /// Goes to a place, and returns the number of frames it took.
    fn travel(&mut self, g: &impl Grid, goal: Tile, done: impl Fn(&Player) -> bool) -> u32 {
        let begin = self.frames;
        let mut bad = HashMap::new();
        let mut map = costs(g, goal, &bad);
        let mut failed: HashMap<(Tile, Move), u32> = HashMap::new();
        let mut out = Vec::new();
        while !done(self) {
            let at = self.tile();
            tries(g, at, &mut out);
            let next = out
                .iter()
                .filter_map(|&m| {
                    let extra = bad.get(&(at, (m.0, m.1))).copied().unwrap_or(0);
                    Some((map.get(&(m.0, m.1))? + price(m.2) + extra, m))
                })
                .min_by_key(|&(d, _)| d);
            let Some((_, next)) = next else {
                self.shot("lost");
                panic!("no way on from {at:?} to {goal:?}");
            };
            self.go(next);
            if self.tile() == (next.0, next.1) {
                continue;
            }
            // A move that fails twice costs more from then on.
            let n = failed.entry((at, next)).or_default();
            *n += 1;
            if *n >= 2 {
                *n = 0;
                println!("  a move that fails: {at:?} to {next:?}");
                *bad.entry((at, (next.0, next.1))).or_insert(0) += 50;
                map = costs(g, goal, &bad);
            }
            if self.frames - begin > 2500 {
                self.shot("lost");
                panic!("lost on the way to {goal:?}, now at {:?}", self.tile());
            }
        }
        self.frames - begin
    }

    /// Where the arrows of the rooms lead from the hero's room.
    fn arrows_lead_to(&self) -> Tile {
        let rooms = self.syms["rooms"];
        let (x, y) = self.tile();
        let (mut cx, mut cy) = (x / 8, y / 8);
        for _ in 0..200 {
            let room = self.r.peek(rooms + (cy * 32 + cx) as u16);
            match room & 7 {
                1 => cx -= 1,
                2 => cx += 1,
                3 => cy -= 1,
                4 => cy += 1,
                5 => return (cx, cy),
                _ => panic!("no arrow in the room {cx}, {cy}"),
            }
        }
        panic!("the arrows go in circles");
    }

    /// Opens the map, looks at it, and goes back to the game.
    fn look_at_the_map(&mut self) {
        self.r.keys.push_back(b'M');
        let frame = self.word("frame");
        self.r.frames(60);
        assert!(self.word("frame") <= frame + 1, "the game goes on");
        self.shot("map");
        // Bytes of the map: the level of the rooms, and the hero's room.
        let count = |v: u8| {
            let rows = 13..13 + 29 * 8;
            let bytes = rows.flat_map(|r| (16..112).map(move |c| c << 8 | r));
            bytes.filter(|&i| self.r.board.vram[i] == v).count()
        };
        let seen = (0..32 * 32)
            .filter(|i| self.r.peek(self.syms["rooms"] + i) & 0x80 != 0)
            .count();
        assert!(count(0x55) >= (seen - 1) * 18, "{seen} rooms are seen");
        assert!(count(0xff) >= 18, "the hero's room is not on the map");
        self.r.keys.push_back(b'Q');
        self.r.frames(20);
        assert!(self.word("frame") > frame, "the game does not go on");
    }

    fn shot(&self, name: &str) {
        if let Ok(dir) = env::var("TEST_UNDECLARED_OUTPUTS_DIR") {
            fs::write(format!("{dir}/{name}.png"), png(&self.r.picture())).unwrap();
        }
    }
}

#[test]
fn the_game_can_be_won() {
    let w = world::generate(world::SEED);
    let closed = Now(&w, false);
    let mut p = Player::start();
    let mut left: Vec<Tile> = w
        .placed
        .iter()
        .filter(|p| p.kind == place::STONE)
        .map(|p| (i32::from(p.x), i32::from(p.y)))
        .collect();
    let all = left.len();
    while !left.is_empty() {
        // The nearest stone, as the arrow of the game has it.
        let at = p.tile();
        let near = |&goal: &Tile| costs(&closed, goal, &HashMap::new()).get(&at).copied();
        let (i, _) = left
            .iter()
            .enumerate()
            .filter_map(|(i, t)| Some((i, near(t)?)))
            .min_by_key(|&(_, d)| d)
            .expect("a stone that can be reached");
        let goal = left.swap_remove(i);
        let have = (all - left.len()) as u8;
        assert_eq!(p.byte("gate_open"), 0);
        // The arrows lead to a stone that is still there.
        let (cx, cy) = p.arrows_lead_to();
        let there = |t: &Tile| (t.0 / 8, t.1 / 8) == (cx, cy);
        assert!(there(&goal) || left.iter().any(there), "room {cx}, {cy}");
        let took = p.travel(&closed, goal, |p| p.byte("stones") == have);
        println!("stone {have} at {goal:?}: {} s", took / 25);
        if have == 6 {
            p.look_at_the_map();
        }
        if have == 8 {
            p.shot("stone");
        }
        if have == 1 {
            assert!(took < 25 * 60, "the first stone takes {} s", took / 25);
        }
    }
    assert_eq!(p.byte("gate_open"), 1, "the gate is closed");
    let altar = w.placed.iter().find(|p| p.kind == place::ALTAR).unwrap();
    // The tiles beside the altar, past the gate.
    let y = i32::from(altar.y) + 1;
    let room = (i32::from(altar.x) / 8, y / 8);
    assert_eq!(p.arrows_lead_to(), room, "the arrows miss the altar");
    let goal = (i32::from(altar.x) - 3, y);
    let took = p.travel(&Now(&w, true), goal, |p| p.byte("won") != 0);
    println!("the altar: {} s, in all {} s", took / 25, p.frames / 25);
    println!(
        "{} of {} dark frames are slow; {} states each, {} at most, of {}",
        p.slow,
        p.dark,
        p.states / u64::from(p.dark),
        p.longest,
        FRAME * 2
    );
    println!("{} hearts lost, {} deaths", p.lost, p.byte("deaths"));
    assert!(p.lost > 0, "no danger on the way");
    // A frame that takes longer than 40 ms is late, and the next one starts
    // at once. On the whole the game must run at 22 frames a second or more.
    let states = p.states / u64::from(p.dark);
    assert!(states < FRAME * 50 / 22, "{states} states a frame");
    p.r.board.joystick = 0;
    p.r.frames(20);
    p.shot("end");
    // A key starts a new game.
    p.r.frames(200);
    p.r.keys.push_back(b'Q');
    p.r.frames(60);
    p.r.keys.push_back(b'Q');
    p.r.frames(40);
    let all = ["stones", "won", "gate_open", "minutes", "kills", "deaths"].map(|n| p.byte(n));
    assert_eq!(all, [0; 6], "not a new game");
    let start = (i32::from(w.start.0), i32::from(w.start.1));
    assert_eq!(p.tile(), start, "the hero is not at the start");
    let frame = p.word("frame");
    p.tick(0);
    assert!(p.word("frame") > frame, "the new game does not run");
}
