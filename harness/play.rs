// SPDX-License-Identifier: Apache-2.0

//! Plays a CP/M game on the harness from a script and saves pictures of the
//! screen.
//!
//! play GAME.COM GAME.MAP OUTDIR SCRIPT
//!
//! The script is a list of words:
//! * `f<n>` runs n frames of 50 Hz;
//! * `j<letters>` holds the joystick: L R U D, J to jump, A to attack, `j`
//!   alone lets go;
//! * `k<text>` types the text;
//! * `shot:<name>` saves OUTDIR/<name>.png and prints the state;
//! * `w:<symbol>=<hex>` writes a byte at a symbol;
//! * `m:<symbol>` prints the two bytes at a symbol;
//! * `p<n>` runs n frames and prints where the time went, by symbol, down
//!   to 0.1%.

use harness::{png, Runner};
use std::collections::HashMap;

/// Reads the global symbols from a wide linker map.
fn symbols(map: &str) -> HashMap<String, u16> {
    let mut out = HashMap::new();
    for line in map.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let mut i = 0;
        while i + 1 < words.len() {
            if let Ok(v) = u32::from_str_radix(words[i], 16) {
                if words[i].len() == 8 && words[i + 1] != "|" {
                    out.insert(words[i + 1].to_string(), v as u16);
                    i += 2;
                    continue;
                }
            }
            i += 1;
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 {
        eprintln!("usage: play GAME.COM GAME.MAP OUTDIR SCRIPT");
        std::process::exit(2);
    }
    let program = std::fs::read(&args[1]).expect("the game");
    let syms = symbols(&std::fs::read_to_string(&args[2]).expect("the map"));
    let sym = |name: &str| *syms.get(name).unwrap_or_else(|| panic!("no symbol {name}"));
    let out = std::path::Path::new(&args[3]);
    std::fs::create_dir_all(out).expect("the output folder");
    let mut r = Runner::new(&program);
    for word in args[4].split_whitespace() {
        if let Some(n) = word.strip_prefix('f') {
            let n: u64 = n.parse().expect("frames");
            let before = r.peek16(sym("frame"));
            let cycles = r.cycles;
            r.frames(n);
            let done = r.peek16(sym("frame")).wrapping_sub(before);
            println!(
                "{word}: {done} game frames, {} states each",
                if done > 0 {
                    (r.cycles - cycles) / u64::from(done)
                } else {
                    0
                }
            );
        } else if let Some(n) = word.strip_prefix('p') {
            let n: u64 = n.parse().expect("frames");
            let mut names: Vec<(u16, &String)> = syms.iter().map(|(k, v)| (*v, k)).collect();
            names.sort();
            let mut time: HashMap<&String, u64> = HashMap::new();
            let end = r.cycles + n * harness::FRAME;
            while r.cycles < end && !r.ended {
                let pc = r.cpu.pc;
                let before = r.cycles;
                r.run(1);
                let i = names.partition_point(|(a, _)| *a <= pc);
                if i > 0 {
                    *time.entry(names[i - 1].1).or_default() += r.cycles - before;
                }
            }
            let mut list: Vec<_> = time.into_iter().collect();
            list.sort_by(|a, b| b.1.cmp(&a.1));
            let total: u64 = list.iter().map(|x| x.1).sum();
            for (name, t) in list.iter().filter(|x| x.1 * 1000 >= total) {
                println!("{:>5.1}% {name}", 100.0 * *t as f64 / total as f64);
            }
        } else if let Some(keys) = word.strip_prefix('j') {
            let mut j = 0u8;
            for c in keys.chars() {
                j |= match c {
                    'R' => 1,
                    'L' => 2,
                    'D' => 4,
                    'U' => 8,
                    'J' => 16,
                    'A' => 32,
                    _ => 0,
                };
            }
            r.board.joystick = j;
        } else if let Some(text) = word.strip_prefix('k') {
            r.keys.extend(text.bytes());
        } else if let Some(rest) = word.strip_prefix("w:") {
            let (name, value) = rest.split_once('=').expect("w:symbol=byte");
            let value = u8::from_str_radix(value, 16).expect("a hex byte");
            r.board.ram[sym(name) as usize] = value;
        } else if let Some(name) = word.strip_prefix("m:") {
            let a = sym(name);
            println!(
                "{name}: {:02x} {:02x}",
                r.peek(a),
                r.peek(a.wrapping_add(1))
            );
        } else if let Some(name) = word.strip_prefix("shot:") {
            std::fs::write(out.join(format!("{name}.png")), png(&r.picture())).expect("write");
            println!(
                "{name}: hero {},{} camera {},{} frame {} ended {} console {:?}",
                r.peek16(sym("hero_x")),
                r.peek16(sym("hero_y")),
                r.peek16(sym("cam_x")),
                r.peek16(sym("cam_y")),
                r.peek16(sym("frame")),
                r.ended,
                r.console
            );
        } else {
            panic!("unknown word {word}");
        }
    }
}
