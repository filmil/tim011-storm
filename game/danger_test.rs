// SPDX-License-Identifier: Apache-2.0

//! Checks the dangers of the world on the harness: the enemies, the spikes,
//! the knife, and what a death does.

use harness::{symbols, Runner};
use oluja_world::art::tile;
use oluja_world::world::{self, enemy, place, Enemy, World, HP_FULL, WH, WW};
use std::collections::HashMap;
use std::env;
use std::fs;

const ATTACK: u8 = 32;
/// Bytes of an actor in actors.s, and where its parts are.
const A_SIZE: usize = 12;
const A_X: u16 = 1;
const A_Y: u16 = 3;
const A_STATE: usize = 6;
const A_HP: u16 = 8;
const A_INDEX: u16 = 9;
const ACTORS: usize = 6;

struct Game {
    r: Runner,
    syms: HashMap<String, u16>,
    w: World,
}

impl Game {
    /// Starts the game and leaves its help.
    fn start() -> Game {
        let program = fs::read(env::var("GAME").unwrap()).unwrap();
        let syms = symbols(&fs::read_to_string(env::var("MAP").unwrap()).unwrap());
        let mut g = Game {
            r: Runner::new(&program),
            syms,
            w: world::generate(world::SEED),
        };
        g.r.frames(100);
        g.r.keys.push_back(b'Q');
        g.r.frames(20);
        g
    }

    fn byte(&self, name: &str) -> u8 {
        self.r.peek(self.syms[name])
    }

    fn word(&self, name: &str) -> u16 {
        self.r.peek16(self.syms[name])
    }

    fn set(&mut self, name: &str, v: usize) {
        let a = self.syms[name] as usize;
        self.r.board.ram[a..a + 2].copy_from_slice(&(v as u16).to_le_bytes());
    }

    fn set_hp(&mut self, hp: u8) {
        let a = self.syms["hero_hp"] as usize;
        self.r.board.ram[a] = hp;
    }

    /// Puts the hero at a tile, and the camera with it.
    fn put(&mut self, x: usize, y: usize) {
        self.set("hero_x", x * 8 + 2);
        self.set("hero_y", y * 8);
        self.set("cam_x", (x * 8).saturating_sub(256));
        self.set("cam_y", (y * 8).saturating_sub(116));
    }

    /// The floor or platform under a tile: the row in which the hero stands
    /// on it.
    fn floor(&self, x: usize, y: usize) -> usize {
        let holds = |t| tile::solid(t) || t == tile::PLAT;
        (y..).find(|&y| holds(self.w.tile(x, y + 1))).unwrap()
    }

    /// The address of enemy `i` when it is awake.
    fn awake(&self, i: usize) -> Option<u16> {
        (0..ACTORS)
            .map(|n| self.syms["actors"] + (n * A_SIZE) as u16)
            .find(|&a| self.r.peek(a) != 0 && usize::from(self.r.peek(a + A_INDEX)) == i)
    }

    /// Runs until `done`, at most some seconds. Says whether it came.
    fn until(&mut self, seconds: u64, done: impl Fn(&Game) -> bool) -> bool {
        for _ in 0..seconds * 25 {
            if done(self) {
                return true;
            }
            self.r.frames(2);
        }
        false
    }

    fn enemies(&self, kind: u8) -> Vec<(usize, Enemy)> {
        let all = self.w.enemies.iter().copied().enumerate();
        all.filter(|(_, e)| e.kind == kind).collect()
    }
}

/// Checks each enemy of a kind in a game of its own, and fails with a list
/// of those for which the check says no.
fn each(kind: u8, what: &str, check: impl Fn(&mut Game, usize) -> bool) {
    let g = Game::start();
    let mut all = g.enemies(kind);
    let n = all.len();
    // Some bats wait high over the floor, where the hero only passes on a
    // ladder or a rope.
    all.retain(|(_, e)| g.floor(e.x as usize, e.y as usize) - e.y as usize <= 10);
    assert!(n - all.len() <= 5, "only {} of {n} near a floor", all.len());
    let bad: Vec<_> = all
        .iter()
        .filter(|(i, e)| {
            let mut g = Game::start();
            // The hero stands where it waits, or on the floor under it.
            let (x, y) = (e.x as usize, e.y as usize);
            g.put(x, g.floor(x, y));
            !check(&mut g, *i)
        })
        .collect();
    let n = bad.len();
    assert!(n == 0, "{n} of {} {what}: {bad:?}", all.len());
}

fn hurts(g: &mut Game, _: usize) -> bool {
    g.until(20, |g| usize::from(g.byte("hero_hp")) < HP_FULL)
}

/// The hero strikes until the enemy is beaten. It is kept well, and looks
/// to the enemy.
fn is_beaten(g: &mut Game, i: usize) -> bool {
    let beaten = g.syms["beaten"] + i as u16;
    g.r.board.joystick = ATTACK;
    for _ in 0..40 * 25 {
        g.set_hp(HP_FULL as u8);
        if let Some(a) = g.awake(i) {
            let left = g.r.peek16(a + A_X) < g.word("hero_x");
            let dir = g.syms["hero_dir"] as usize;
            g.r.board.ram[dir] = u8::from(left);
        }
        g.r.frames(2);
        if g.r.peek(beaten) != 0 {
            // It does not come back.
            g.r.board.joystick = 0;
            g.r.frames(50);
            return g.byte("kills") >= 1 && g.awake(i).is_none();
        }
    }
    false
}

#[test]
fn rats_hurt() {
    each(enemy::RAT, "rats do not hurt", hurts);
}

#[test]
fn the_knife_beats_rats() {
    each(enemy::RAT, "rats are not beaten", is_beaten);
}

#[test]
fn bats_hurt() {
    each(enemy::BAT, "bats do not hurt", hurts);
}

#[test]
fn the_knife_beats_bats() {
    each(enemy::BAT, "bats are not beaten", is_beaten);
}

#[test]
fn spiders_hurt() {
    each(enemy::SPIDER, "spiders do not hurt", hurts);
}

#[test]
fn the_knife_beats_spiders() {
    each(enemy::SPIDER, "spiders are not beaten", is_beaten);
}

#[test]
fn an_enemy_shows_in_the_light() {
    let mut g = Game::start();
    // The hero stands two tiles beside it, on the same floor.
    let (i, e) = g
        .enemies(enemy::RAT)
        .into_iter()
        .find(|(_, e)| g.floor(e.x as usize - 2, e.y as usize - 1) == e.y as usize)
        .expect("a rat on a long floor");
    let (x, y) = (e.x as usize, e.y as usize);
    g.put(x - 2, y);
    assert!(g.until(5, |g| g.awake(i).is_some()), "the rat sleeps");
    // Its eye or tail is somewhere in its 8 by 4 pixels, full bright, in
    // each of a few frames, looked at when the frame is done.
    for _ in 0..8 {
        let frame = g.word("frame");
        while g.word("frame") == frame {
            g.r.run(500);
        }
        let a = g.awake(i).expect("the rat is gone");
        let sx = usize::from(g.r.peek16(a + A_X) - g.word("cam_x"));
        let sy = usize::from(g.r.peek16(a + A_Y) - g.word("cam_y"));
        let p = g.r.picture();
        let bright = (sy..sy + 4)
            .flat_map(|y| p[y * 512 + sx..][..7].iter())
            .filter(|&&level| level == 3)
            .count();
        assert!(bright >= 4, "{bright} bright pixels of the rat");
    }
}

/// A place in the world where the hero stands on spikes or thorns.
fn sharp(w: &World) -> (usize, usize) {
    (32..WH - 1)
        .flat_map(|y| (0..WW).map(move |x| (x, y)))
        .find(|&(x, y)| tile::hurts(w.tile(x, y)) && tile::solid(w.tile(x, y + 1)))
        .expect("spikes")
}

#[test]
fn spikes_hurt_once_in_a_while() {
    let mut g = Game::start();
    let (x, y) = sharp(&g.w);
    g.put(x, y);
    assert!(g.until(2, |g| usize::from(g.byte("hero_hp")) == HP_FULL - 1));
    // Then it has more than a second to get away.
    g.r.frames(60);
    assert_eq!(usize::from(g.byte("hero_hp")), HP_FULL - 1, "too fast");
    // And then they hurt again.
    assert!(g.until(3, |g| usize::from(g.byte("hero_hp")) < HP_FULL - 1));
}

#[test]
fn a_spider_takes_two_hits_and_every_fourth_one_heals() {
    let mut g = Game::start();
    let (i, e) = g.enemies(enemy::SPIDER)[0];
    let (x, y) = (e.x as usize, e.y as usize);
    for (kills, hp, want) in [(2, 3, 3), (3, 3, 4), (3, HP_FULL, HP_FULL)] {
        g = Game::start();
        let a = g.syms["kills"] as usize;
        g.r.board.ram[a] = kills;
        // The spider is down beside the hero, and waits there.
        g.put(x, g.floor(x, y));
        assert!(g.until(5, |g| g.awake(i).is_some()), "it sleeps");
        let a = g.awake(i).unwrap() as usize;
        let hero = [g.word("hero_x") + 7, g.word("hero_y") + 1];
        g.r.board.ram[a + 1..a + 3].copy_from_slice(&hero[0].to_le_bytes());
        g.r.board.ram[a + 3..a + 5].copy_from_slice(&hero[1].to_le_bytes());
        g.r.board.ram[a + A_STATE..a + A_STATE + 2].copy_from_slice(&[2, 250]);
        let dir = g.syms["hero_dir"] as usize;
        g.r.board.ram[dir] = 0;
        g.set_hp(hp as u8);
        assert_eq!(g.r.peek(a as u16 + A_HP), 2);
        g.r.board.joystick = ATTACK;
        assert!(g.until(1, |g| g.r.peek(a as u16 + A_HP) == 1), "no hit");
        g.r.board.joystick = 0;
        g.r.frames(30);
        assert!(g.awake(i).is_some(), "one hit beats it");
        g.r.board.joystick = ATTACK;
        assert!(g.until(1, |g| g.byte("kills") == kills + 1), "not beaten");
        assert_eq!(usize::from(g.byte("hero_hp")), want, "after {kills}");
    }
}

#[test]
fn the_knife_does_not_hit_behind_the_hero() {
    let mut g = Game::start();
    let (i, e) = g.enemies(enemy::SPIDER)[0];
    let (x, y) = (e.x as usize, e.y as usize);
    g.put(x, g.floor(x, y));
    assert!(g.until(5, |g| g.awake(i).is_some()), "it sleeps");
    let a = g.awake(i).unwrap() as usize;
    // It waits just left of the hero, who looks to the right.
    let at = g.word("hero_x") - 6;
    g.r.board.ram[a + 1..a + 3].copy_from_slice(&at.to_le_bytes());
    let at = g.word("hero_y") + 1;
    g.r.board.ram[a + 3..a + 5].copy_from_slice(&at.to_le_bytes());
    g.r.board.ram[a + A_STATE..a + A_STATE + 2].copy_from_slice(&[2, 250]);
    let dir = g.syms["hero_dir"] as usize;
    g.r.board.ram[dir] = 0;
    g.r.board.joystick = ATTACK;
    g.r.frames(60);
    assert_eq!(g.r.peek(a as u16 + A_HP), 2, "hit from behind");
}

#[test]
fn the_hero_shows_at_the_sides_of_the_world() {
    let mut g = Game::start();
    let stands = |g: &Game, x: usize, y: usize| {
        tile::solid(g.w.tile(x, y + 1)) && (0..4).all(|d| g.w.tile(x, y - d) == tile::AIR)
    };
    for xs in [WW - 4..WW - 1, 1..4] {
        let (x, y) = (40..WH - 1)
            .flat_map(|y| xs.clone().map(move |x| (x, y)))
            .find(|&(x, y)| stands(&g, x, y))
            .expect("a floor at the side");
        g.put(x, y);
        g.r.frames(50);
        let sx = usize::from(g.word("hero_x") - g.word("cam_x"));
        let sy = usize::from(g.word("hero_y") - g.word("cam_y"));
        let p = g.r.picture();
        let bright = (sy..sy + 8)
            .flat_map(|y| p[y * 512 + sx..][..5].iter())
            .filter(|&&level| level == 3)
            .count();
        assert!(bright >= 10, "{bright} bright pixels at column {sx}");
    }
}

#[test]
fn a_dead_hero_wakes_at_the_last_stone() {
    let mut g = Game::start();
    let start = (g.word("hero_x"), g.word("hero_y"));
    let (x, y) = sharp(&g.w);
    let die = |g: &mut Game| {
        let deaths = g.byte("deaths");
        g.set_hp(1);
        g.put(x, y);
        assert!(g.until(5, |g| g.byte("deaths") == deaths + 1), "no death");
        g.r.frames(20);
        assert!(g.r.picture().contains(&3), "no page for the death");
        let frame = g.word("frame");
        g.r.frames(40);
        assert_eq!(g.word("frame"), frame, "the game runs under the page");
        g.r.frames(100);
        g.r.keys.push_back(b'Q');
        assert!(
            g.until(3, |g| g.word("frame") != frame),
            "it does not go on"
        );
        assert_eq!(usize::from(g.byte("hero_hp")), HP_FULL, "not well");
    };
    // What is beaten stays beaten after a death.
    let beaten = g.syms["beaten"];
    g.r.board.ram[beaten as usize] = 1;
    die(&mut g);
    assert_eq!(g.r.peek(beaten), 1, "a beaten enemy is back");
    assert_eq!((g.word("hero_x"), g.word("hero_y")), start, "not the start");
    // A stone makes the hero well, and is where it wakes from then on.
    let stone = g.w.placed.iter().find(|p| p.kind == place::STONE).unwrap();
    let (sx, sy) = (stone.x as usize, stone.y as usize);
    g.set_hp(3);
    g.put(sx, sy);
    assert!(g.until(3, |g| g.byte("stones") == 1), "no stone");
    assert!(usize::from(g.byte("hero_hp")) >= HP_FULL - 1, "not healed");
    die(&mut g);
    let at = (g.word("hero_x") / 8, g.word("hero_y") / 8);
    assert_eq!(at.0 as usize, sx, "not at the stone");
    assert!((at.1 as usize).abs_diff(sy) <= 1, "not at the stone");
    assert_eq!(g.byte("stones"), 1, "the stone is lost");
}
