// SPDX-License-Identifier: Apache-2.0

//! Generates the world and every picture of Oluja, and writes them as
//! assembly for sdasz80.
//!
//! ```text
//! gen --asm world.s --inc world.inc [--map map.png] [--seed N]
//! ```
//!
//! `--map` draws the whole world at one pixel a tile, for looking at it.

// Tile grids are indexed by row and column throughout.
#![allow(clippy::needless_range_loop)]

mod art;
mod emit;
mod png;
mod world;

use std::process::ExitCode;

/// The seed of the released world.
const SEED: u64 = 2027;

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut seed = SEED;
    let mut outputs = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let value = args
            .get(i + 1)
            .ok_or(format!("{} needs a value", args[i]))?;
        match args[i].as_str() {
            "--seed" => seed = value.parse().map_err(|e| format!("--seed: {e}"))?,
            "--asm" | "--inc" | "--map" => outputs.push((args[i].clone(), value.clone())),
            other => return Err(format!("unknown argument {other}")),
        }
        i += 2;
    }
    let w = world::generate(seed);
    for (kind, path) in outputs {
        let bytes = match kind.as_str() {
            "--asm" => emit::assembly(&w).into_bytes(),
            "--inc" => emit::include(&w).into_bytes(),
            _ => png::map(&w),
        };
        std::fs::write(&path, bytes).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gen: {e}");
            ExitCode::FAILURE
        }
    }
}
