// SPDX-License-Identifier: Apache-2.0

//! Makes a TIM-011 diskette that starts a program at power on.
//!
//! ```text
//! mkboot SYSTEM.img PROGRAM.COM NAME OUT.img
//! ```
//!
//! It copies a ZCPR3 system diskette, adds the program as a user 0 file
//! named `NAME.COM`, and adds `;NAME` to the end of the `START` alias, which
//! the system runs when it starts.
//!
//! The diskette has 2 system tracks of 5 KB, then the directory of 256
//! entries in the first 4 blocks of 2 KB. Block numbers take 2 bytes, so an
//! entry holds 8 blocks, or 16 KB.

use std::error::Error;
use std::fs;

/// The byte where the directory starts: after the 2 system tracks.
const DIR: usize = 0x2800;
/// Bytes in a block.
const BLOCK: usize = 2048;
/// Entries in the directory.
const ENTRIES: usize = 256;
/// Blocks that the directory takes.
const DIR_BLOCKS: usize = 4;
/// Blocks in one directory entry.
const ENTRY_BLOCKS: usize = 8;
/// Bytes in a CP/M record.
const RECORD: usize = 128;
/// An empty directory entry starts with this byte.
const EMPTY: u8 = 0xe5;
/// The longest command line that the system takes.
const MAX_LINE: usize = 200;
/// Where the text of an alias starts in its file.
const ALIAS_TEXT: usize = 0x1e;
/// The mark in front of the text of an alias.
const ALIAS_MARK: &[u8] = b"Z3 ALIAS";

/// The name and type of a file as a directory entry holds them.
fn fcb_name(name: &str, kind: &str) -> Vec<u8> {
    format!("{name:<8}{kind:<3}").into_bytes()
}

fn block_at(b: usize) -> usize {
    DIR + b * BLOCK
}

/// Returns the diskette with the program on it, set to start it.
pub fn make(system: &[u8], program: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let name = name.to_ascii_uppercase();
    if name.is_empty() || name.len() > 8 {
        return Err(format!("{name}: a name has 1 to 8 letters"));
    }
    let mut d = system.to_vec();
    if d.len() <= DIR + DIR_BLOCKS * BLOCK {
        return Err("the system diskette is too small".into());
    }
    let com = fcb_name(&name, "COM");
    let mut used = vec![false; (d.len() - DIR) / BLOCK];
    let mut free = Vec::new();
    let mut start = None;
    for i in 0..ENTRIES {
        let e = DIR + 32 * i;
        if d[e] == EMPTY {
            free.push(e);
            continue;
        }
        if d[e] == 0 && d[e + 1..e + 12] == com[..] {
            return Err(format!("{name}.COM is already on the diskette"));
        }
        if d[e] == 0 && d[e + 1..e + 12] == fcb_name("START", "COM")[..] && d[e + 12] == 0 {
            start = Some(usize::from(d[e + 16]) | usize::from(d[e + 17]) << 8);
        }
        for j in (16..32).step_by(2) {
            let b = usize::from(d[e + j]) | usize::from(d[e + j + 1]) << 8;
            if b != 0 && b < used.len() {
                used[b] = true;
            }
        }
    }

    // The program, filled to whole records with ^Z.
    let records = program.len().div_ceil(RECORD);
    let mut data = program.to_vec();
    data.resize(records * RECORD, 0x1a);
    let blocks: Vec<usize> = (DIR_BLOCKS..used.len())
        .filter(|&b| !used[b])
        .take(data.len().div_ceil(BLOCK))
        .collect();
    if blocks.len() * BLOCK < data.len() {
        return Err("the diskette is full".into());
    }
    let extents = blocks.len().div_ceil(ENTRY_BLOCKS);
    if free.len() < extents {
        return Err("the directory is full".into());
    }
    for (k, &b) in blocks.iter().enumerate() {
        let part = &data[k * BLOCK..data.len().min((k + 1) * BLOCK)];
        d[block_at(b)..block_at(b) + part.len()].copy_from_slice(part);
    }
    for (x, &e) in free.iter().take(extents).enumerate() {
        let mut entry = [0u8; 32];
        entry[1..12].copy_from_slice(&com);
        entry[12] = x as u8;
        entry[15] = (records - RECORD * x).min(RECORD) as u8;
        for (j, &b) in blocks[ENTRY_BLOCKS * x..]
            .iter()
            .take(ENTRY_BLOCKS)
            .enumerate()
        {
            entry[16 + 2 * j] = b as u8;
            entry[17 + 2 * j] = (b >> 8) as u8;
        }
        d[e..e + 32].copy_from_slice(&entry);
    }

    // The START alias runs the program last.
    let a = block_at(start.ok_or("no START.COM on the diskette")?);
    if &d[a + ALIAS_TEXT - ALIAS_MARK.len()..a + ALIAS_TEXT] != ALIAS_MARK {
        return Err("START.COM is not an alias".into());
    }
    let text = a + ALIAS_TEXT;
    let end = text
        + d[text..a + BLOCK]
            .iter()
            .position(|&c| c == 0)
            .ok_or("the alias has no end")?;
    let add = format!(";{name}").into_bytes();
    if end - text + add.len() > MAX_LINE {
        return Err("the START alias has no room for the program".into());
    }
    if d[end..end + add.len() + 1].iter().any(|&c| c != 0) {
        return Err("the START alias has no room after its text".into());
    }
    d[end..end + add.len()].copy_from_slice(&add);
    Ok(d)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [system, program, name, out] = &args[..] else {
        return Err("usage: mkboot SYSTEM.img PROGRAM.COM NAME OUT.img".into());
    };
    let disk = make(&fs::read(system)?, &fs::read(program)?, name)?;
    fs::write(out, disk)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A diskette with only START.COM on it, in block 4.
    fn system() -> Vec<u8> {
        let mut d = vec![EMPTY; 819200];
        let e = DIR;
        d[e..e + 32].fill(0);
        d[e + 1..e + 12].copy_from_slice(&fcb_name("START", "COM"));
        d[e + 15] = 2;
        d[e + 16] = 4;
        let a = block_at(4);
        d[a..a + 256].fill(0);
        d[a + ALIAS_TEXT - ALIAS_MARK.len()..a + ALIAS_TEXT].copy_from_slice(ALIAS_MARK);
        d[a + ALIAS_TEXT..a + ALIAS_TEXT + 4].copy_from_slice(b"ECHO");
        d
    }

    #[test]
    fn adds_the_program_and_starts_it() {
        let program: Vec<u8> = (0..20000u32).map(|i| i as u8).collect();
        let d = make(&system(), &program, "game").unwrap();
        let a = block_at(4) + ALIAS_TEXT;
        assert_eq!(&d[a..a + 10], b"ECHO;GAME\0");
        // Two entries: 16 KB and the rest.
        let e = DIR + 32;
        assert_eq!(&d[e + 1..e + 12], b"GAME    COM");
        assert_eq!((d[e + 12], d[e + 15], d[e + 16]), (0, 128, 5));
        assert_eq!(
            (d[e + 32 + 12], d[e + 32 + 15], d[e + 32 + 16]),
            (1, 29, 13)
        );
        assert_eq!(&d[block_at(5)..block_at(5) + 20000], &program[..]);
        assert_eq!(d[block_at(5) + 20000], 0x1a);
    }

    #[test]
    fn refuses_a_second_copy() {
        let d = make(&system(), b"x", "GAME").unwrap();
        assert!(make(&d, b"x", "GAME").is_err());
    }
}
