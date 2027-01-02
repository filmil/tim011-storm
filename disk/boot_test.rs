// SPDX-License-Identifier: Apache-2.0

//! Starts the TIM-011 from the game's diskette, with the free boot ROM and
//! keyboard ROM and the system of the diskette, and checks that the game
//! comes up by itself.
//! Its help must be on the screen, and after a key its status line, as the
//! game draws them when it runs alone in the harness.

use std::env;
use std::fs;
use tim011::disk::Disk;
use tim011::machine::{Machine, FRAME_CYCLES};
use tim011::CLOCK_HZ;

/// The rows of the status line at the bottom of the screen.
const HUD_ROWS: std::ops::Range<usize> = 242..250;
/// The rows of the title of the help.
const TITLE_ROWS: std::ops::Range<usize> = 8..16;
/// Bytes in a row of video memory: one for each 4 pixels.
const COLUMNS: usize = 128;
/// Seconds from power on until the game runs, with some to spare.
const START_SECONDS: u32 = 40;

fn read(var: &str) -> Vec<u8> {
    let path = env::var(var).unwrap_or_else(|_| panic!("{var} is not set"));
    fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The status line, a byte for each column of each row, from video memory
/// laid out as the game addresses it: column * 256 + row.
fn rows(vram: &[u8], rows: std::ops::Range<usize>) -> Vec<u8> {
    rows.flat_map(|row| (0..COLUMNS).map(move |col| vram[col << 8 | row]))
        .collect()
}

#[test]
fn the_diskette_starts_the_game() {
    // The help and the status line the game draws, from the harness.
    let mut alone = harness::Runner::new(&read("GAME"));
    alone.frames(100);
    let title = rows(&alone.board.vram, TITLE_ROWS);
    assert!(title.iter().any(|&b| b != 0), "the harness drew no help");
    alone.keys.push_back(b'Q');
    alone.frames(100);
    let want = rows(&alone.board.vram, HUD_ROWS);
    assert!(
        want.iter().any(|&b| b != 0),
        "the harness drew no status line"
    );

    let mut m = Machine::new(&read("BOOT_ROM"), &read("KEYBOARD_ROM"), 48_000).unwrap();
    m.insert(0, Some(Disk::from_image(read("DISK"), true).unwrap()));
    run(&mut m, START_SECONDS);
    same(
        &title,
        &rows(m.video_memory().0, TITLE_ROWS),
        "the title of the help",
    );
    m.type_text("Q");
    run(&mut m, 3);
    same(
        &want,
        &rows(m.video_memory().0, HUD_ROWS),
        "the status line",
    );
}

fn run(m: &mut Machine, seconds: u32) {
    let mut left = u64::from(seconds) * u64::from(CLOCK_HZ);
    while left > 0 {
        let n = left.min(u64::from(FRAME_CYCLES)) as u32;
        m.run(n);
        m.take_samples();
        left -= u64::from(n);
    }
}

fn same(want: &[u8], got: &[u8], what: &str) {
    let differ = want.iter().zip(got).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "{differ} bytes of {what} differ");
}
