// SPDX-License-Identifier: Apache-2.0

//! Turns the Intel HEX output of the linker into a CP/M program, which is
//! the memory image from 100h on.
//!
//! ```text
//! ihx2com IN.ihx OUT.com
//! ```

use std::process::ExitCode;

/// The highest address a program may reach. The CP/M of the TIM-011 keeps
/// its BDOS above this.
const TOP: usize = 0xc000;

fn parse(text: &str) -> Result<Vec<(usize, Vec<u8>)>, String> {
    let mut out = Vec::new();
    let mut base = 0usize;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let hex = line
            .strip_prefix(':')
            .ok_or_else(|| format!("line {}: no colon", n + 1))?;
        let bytes: Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16))
            .collect::<Result<_, _>>()
            .map_err(|e| format!("line {}: {e}", n + 1))?;
        if bytes.len() < 5 || bytes.iter().fold(0u8, |a, b| a.wrapping_add(*b)) != 0 {
            return Err(format!("line {}: bad record", n + 1));
        }
        let len = bytes[0] as usize;
        let addr = (bytes[1] as usize) << 8 | bytes[2] as usize;
        match bytes[3] {
            0 => out.push((base + addr, bytes[4..4 + len].to_vec())),
            1 => break,
            4 => base = ((bytes[4] as usize) << 8 | bytes[5] as usize) << 16,
            _ => {}
        }
    }
    Ok(out)
}

fn image(records: &[(usize, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let end = records
        .iter()
        .map(|(a, d)| a + d.len())
        .max()
        .ok_or("no data")?;
    if end > TOP {
        return Err(format!("the program ends at {end:04x}h, above {TOP:04x}h"));
    }
    let mut out = vec![0u8; end.saturating_sub(0x100)];
    for (addr, data) in records {
        if *addr < 0x100 {
            return Err(format!("data at {addr:04x}h, below 100h"));
        }
        out[addr - 0x100..addr - 0x100 + data.len()].copy_from_slice(data);
    }
    Ok(out)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: ihx2com IN.ihx OUT.com");
        return ExitCode::FAILURE;
    }
    let result = std::fs::read_to_string(&args[1])
        .map_err(|e| e.to_string())
        .and_then(|t| parse(&t))
        .and_then(|r| image(&r))
        .and_then(|img| std::fs::write(&args[2], img).map_err(|e| e.to_string()));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ihx2com: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_an_image_from_100h() {
        let r = parse(":03010000C3000138\n:00000001FF\n").unwrap();
        assert_eq!(image(&r).unwrap(), vec![0xc3, 0x00, 0x01]);
    }

    #[test]
    fn refuses_a_bad_checksum() {
        assert!(parse(":03010000C3000139\n").is_err());
    }

    #[test]
    fn refuses_data_below_100h() {
        let r = parse(":0100000000FF\n").unwrap();
        assert!(image(&r).is_err());
    }
}
