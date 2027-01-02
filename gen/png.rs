// SPDX-License-Identifier: Apache-2.0

//! Pictures of the world for people: the whole map at one pixel a tile.

use crate::art::tile;
use crate::world::{place, World, WH, WW};

/// Encodes RGB pixels as a PNG file without compression.
pub fn encode(width: usize, height: usize, rgb: &[u8]) -> Vec<u8> {
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for b in bytes {
            crc ^= u32::from(*b);
            for _ in 0..8 {
                crc = crc >> 1 ^ if crc & 1 != 0 { 0xedb8_8320 } else { 0 };
            }
        }
        !crc
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc32(&body).to_be_bytes());
    }
    let mut raw = Vec::new();
    for row in rgb.chunks(width * 3) {
        raw.push(0);
        raw.extend(row);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(0xffff).collect();
    for (i, block) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(*block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for v in &raw {
        a = (a + u32::from(*v)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend((b << 16 | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend((width as u32).to_be_bytes());
    ihdr.extend((height as u32).to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The whole world, one pixel a tile, colored by kind and theme.
pub fn map(w: &World) -> Vec<u8> {
    let bands = [[90, 90, 80], [110, 100, 90], [60, 100, 110], [100, 70, 50]];
    let mut rgb = vec![0u8; WW * WH * 3];
    for y in 0..WH {
        for x in 0..WW {
            let t = w.tile(x, y);
            let c: [u8; 3] = match t {
                tile::AIR => [8, 8, 12],
                tile::TORCH => [255, 150, 40],
                tile::STONE => [120, 230, 255],
                tile::PLAT => [150, 110, 60],
                tile::LADDER | tile::ROPE => [220, 220, 130],
                tile::SPIKES | tile::HAZARD => [220, 60, 60],
                tile::WATER => [40, 80, 200],
                tile::BREAK | tile::CRUMBLE => [180, 140, 100],
                tile::GATE => [255, 120, 60],
                tile::ALTAR => [255, 240, 120],
                _ => bands[w.theme(x, y)],
            };
            rgb[(y * WW + x) * 3..][..3].copy_from_slice(&c);
        }
    }
    for p in &w.placed {
        let c = match p.kind {
            place::STONE => [120, 230, 255],
            place::GUARDIAN => [255, 0, 255],
            place::START => [255, 60, 60],
            _ => [255, 240, 120],
        };
        for d in 0..2 {
            let (x, y) = (p.x as usize + d, p.y as usize);
            if x < WW && y < WH {
                rgb[(y * WW + x) * 3..][..3].copy_from_slice(&c);
            }
        }
    }
    encode(WW, WH, &rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_png_file() {
        let png = encode(2, 1, &[0, 0, 0, 255, 255, 255]);
        assert_eq!(&png[1..4], b"PNG");
    }
}
