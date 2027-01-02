// SPDX-License-Identifier: Apache-2.0

//! Runs a CP/M program for the TIM-011 on the simulator's CPU, without a ROM
//! and without CP/M itself.
//!
//! The board has 64 KB of memory, the video memory at I/O port 8000h and up,
//! and the sound card. A call to 0005h is answered by a small BDOS: console
//! output is collected, and console input comes from a queue of keys. A jump
//! to 0000h ends the program.

use std::collections::VecDeque;
use tim011::onchip::Pins;
use tim011::z180::{Bus, Z180};

/// The clock of the TIM-011.
pub const CLOCK_HZ: u64 = 6_144_000;
/// Clock states in one 50 Hz frame.
pub const FRAME: u64 = CLOCK_HZ / 50;
/// Where the BDOS seems to be. CP/M programs read this from 0006h.
pub const BDOS: u16 = 0xd406;

/// Where the harness puts a few instructions that run before the program.
const SETUP: u16 = 0x80;

/// The pictures of the screen are 512 by 256 levels.
pub const WIDTH: usize = 512;
pub const HEIGHT: usize = 256;

/// Everything the CPU sees.
pub struct Board {
    pub ram: Vec<u8>,
    pub vram: Vec<u8>,
    /// The selected register of the sound chip and its registers.
    pub ay_select: u8,
    pub ay: [u8; 16],
    /// The joystick: bit 0 right, then left, down, up, and fire in bit 4.
    pub joystick: u8,
    /// Writes to the video memory, counted.
    pub video_writes: u64,
}

impl Bus for Board {
    fn mem_read(&mut self, addr: u32) -> u8 {
        self.ram[(addr & 0xffff) as usize]
    }
    fn mem_write(&mut self, addr: u32, value: u8) {
        self.ram[(addr & 0xffff) as usize] = value;
    }
    fn io_read(&mut self, port: u16) -> u8 {
        if port & 0x8000 != 0 {
            return self.vram[(port & 0x7fff) as usize];
        }
        match port as u8 {
            0xf8..=0xff => {
                if self.ay_select == 14 {
                    !self.joystick
                } else {
                    self.ay[(self.ay_select & 15) as usize]
                }
            }
            _ => 0xff,
        }
    }
    fn io_write(&mut self, port: u16, value: u8) {
        if port & 0x8000 != 0 {
            self.vram[(port & 0x7fff) as usize] = value;
            self.video_writes += 1;
            return;
        }
        match port as u8 {
            0xf0..=0xf7 => self.ay[(self.ay_select & 15) as usize] = value,
            0xf8..=0xff => self.ay_select = value,
            _ => {}
        }
    }
    /// No disk controller asks for DMA.
    fn dreq1(&self) -> bool {
        false
    }
    fn tend1(&mut self) {}
    fn pins(&self) -> Pins {
        Pins {
            int: [false; 3],
            rxa: [true; 2],
        }
    }
}

/// A program running on the board.
pub struct Runner {
    pub cpu: Z180,
    pub board: Board,
    /// Clock states since the start.
    pub cycles: u64,
    /// Keys waiting for the program.
    pub keys: VecDeque<u8>,
    /// What the program printed.
    pub console: String,
    /// Whether the program has ended.
    pub ended: bool,
}

impl Runner {
    /// Loads a program at 100h.
    pub fn new(program: &[u8]) -> Runner {
        let mut ram = vec![0u8; 0x10000];
        ram[0x100..0x100 + program.len()].copy_from_slice(program);
        // JP BDOS at 0005h, as CP/M has it.
        ram[5] = 0xc3;
        ram[6..8].copy_from_slice(&BDOS.to_le_bytes());
        // The boot ROM of the computer sets the wait states: one for the
        // memory and three for I/O. LD A,6Ch; OUT0 (DCNTL),A; JP 100h.
        let setup = [0x3e, 0x6c, 0xed, 0x39, 0x32, 0xc3, 0x00, 0x01];
        ram[SETUP as usize..][..setup.len()].copy_from_slice(&setup);
        let mut cpu = Z180::new();
        cpu.pc = SETUP;
        cpu.sp = BDOS - 6;
        Runner {
            cpu,
            board: Board {
                ram,
                vram: vec![0; 0x8000],
                ay_select: 0,
                ay: [0; 16],
                joystick: 0,
                video_writes: 0,
            },
            cycles: 0,
            keys: VecDeque::new(),
            console: String::new(),
            ended: false,
        }
    }

    fn ret(&mut self) {
        let sp = self.cpu.sp as usize;
        self.cpu.pc = u16::from_le_bytes([self.board.ram[sp], self.board.ram[sp + 1]]);
        self.cpu.sp = self.cpu.sp.wrapping_add(2);
    }

    fn bdos(&mut self) {
        let e = self.cpu.de as u8;
        let function = self.cpu.bc as u8;
        let mut a = 0u8;
        match function {
            1 => a = self.keys.pop_front().unwrap_or(0),
            2 => self.console.push(e as char),
            6 => match e {
                0xff => a = self.keys.pop_front().unwrap_or(0),
                0xfe => a = if self.keys.is_empty() { 0 } else { 0xff },
                _ => self.console.push(e as char),
            },
            9 => {
                let mut p = self.cpu.de as usize;
                while self.board.ram[p] != b'$' && p < 0xffff {
                    self.console.push(self.board.ram[p] as char);
                    p += 1;
                }
            }
            11 => a = if self.keys.is_empty() { 0 } else { 0xff },
            12 => self.cpu.hl = 0x0022,
            _ => {}
        }
        self.cpu.a = a;
        self.cpu.hl = (self.cpu.hl & 0xff00) | a as u16;
        self.ret();
        self.cycles += 200;
    }

    /// Runs for `states` clock states, or until the program ends.
    pub fn run(&mut self, states: u64) {
        let end = self.cycles + states;
        while self.cycles < end && !self.ended {
            match self.cpu.pc {
                0x0000 => {
                    self.ended = true;
                    return;
                }
                0x0005 | BDOS => {
                    self.bdos();
                    continue;
                }
                _ => {}
            }
            self.cycles += u64::from(self.cpu.step(&mut self.board));
        }
    }

    /// Runs for a number of 50 Hz frames.
    pub fn frames(&mut self, n: u64) {
        self.run(n * FRAME);
    }

    /// The screen as levels, one byte a pixel.
    pub fn picture(&self) -> Vec<u8> {
        let mut out = vec![0u8; WIDTH * HEIGHT];
        for y in 0..HEIGHT {
            for x in 0..WIDTH / 4 {
                let v = self.board.vram[x << 8 | y];
                for i in 0..4 {
                    out[y * WIDTH + x * 4 + i] = v >> (2 * i) & 3;
                }
            }
        }
        out
    }

    /// Reads a byte of memory, for looking at the program's variables.
    pub fn peek(&self, addr: u16) -> u8 {
        self.board.ram[addr as usize]
    }

    pub fn peek16(&self, addr: u16) -> u16 {
        u16::from_le_bytes([self.peek(addr), self.peek(addr.wrapping_add(1))])
    }
}

/// Reads the global symbols from a wide linker map.
pub fn symbols(map: &str) -> std::collections::HashMap<String, u16> {
    let mut out = std::collections::HashMap::new();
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

/// Encodes a picture of levels as a grayscale PNG file, without
/// compression, each pixel doubled across and tripled down to the shape of
/// the tube.
pub fn png(picture: &[u8]) -> Vec<u8> {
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
    let (w, h) = (WIDTH * 2, HEIGHT * 3);
    let mut raw = Vec::new();
    for row in picture.chunks(WIDTH) {
        let line: Vec<u8> = row.iter().flat_map(|p| [p * 85, p * 85]).collect();
        for _ in 0..3 {
            raw.push(0);
            raw.extend(&line);
        }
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
    ihdr.extend((w as u32).to_be_bytes());
    ihdr.extend((h as u32).to_be_bytes());
    ihdr.extend([8, 0, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_a_bdos_print_and_ends() {
        // LD C,9; LD DE,msg; CALL 5; JP 0; msg: "HI$"
        let program = [
            0x0e, 0x09, 0x11, 0x0b, 0x01, 0xcd, 0x05, 0x00, 0xc3, 0x00, 0x00, b'H', b'I', b'$',
        ];
        let mut r = Runner::new(&program);
        r.run(10_000);
        assert!(r.ended);
        assert_eq!(r.console, "HI");
    }

    #[test]
    fn writes_the_video_memory_through_io() {
        // LD BC,8105h; LD A,0FFh; OUT (C),A; JP 0
        let program = [0x01, 0x05, 0x81, 0x3e, 0xff, 0xed, 0x79, 0xc3, 0x00, 0x00];
        let mut r = Runner::new(&program);
        r.run(10_000);
        let p = r.picture();
        assert_eq!(&p[5 * WIDTH + 4..5 * WIDTH + 8], &[3, 3, 3, 3]);
    }
}
