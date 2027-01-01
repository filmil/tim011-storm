# Design of Oluja

Oluja is a platformer for the TIM-011.
A small hero with a torch climbs from the bottom of a deep dark world to the
ruins on top, where a thunderstorm rages.
On the way the hero collects the twelve thunder stones.
With all twelve, the gate to the altar on the surface opens.

This file states how the game draws fast enough, how the world fits in
memory, and how the parts fit together.

## The machine

* HD64180 at 6.144 MHz: 122880 clock states in one 50 Hz frame.
* 512 by 256 pixels, four levels, 32 KB of video memory.
  The CPU reaches it only through I/O: port `8000h + column * 256 + row`,
  where a column is four pixels.
  The leftmost pixel of a byte is in its two lowest bits.
* The keyboard sends key codes with autorepeat and no release codes.
  The game sets a short repeat delay and a high repeat speed, as `KBD YSHN`
  does, and treats a key as held while its repeats keep coming.
  The joystick on the sound card gives true presses and releases.

## Drawing fast

A full redraw of the screen takes about five frames.
The game avoids it almost always:

1. **Darkness.**
   The screen is black except for the light of the torch and the status
   line.
   Only the lit window around the hero is drawn in a frame: an ellipse at
   most 40 bytes (160 pixels) wide and 107 rows high.
   Inside the light, open air shows a faint back wall, which costs nothing
   there because every byte of the window is written anyway.
   The flash and its fade draw air black, so black tiles can be skipped.
2. **Row output with `OUTD`.**
   `OUTD` decrements B, writes (HL) to port BC and decrements HL.
   B selects the column, so one unrolled run of `OUTD` writes a row of the
   window from a buffer at 12 states a byte.
3. **Scrolling in the dark.**
   The camera follows the hero with a small dead zone.
   The lit window is drawn anew in every frame anyway, so scrolling costs
   nothing; the rest of the screen stays black.
   While a lightning picture fades, the camera holds still and the light
   moves on the screen; afterwards the camera catches up.
4. **A tiny hero.**
   The hero is 5 pixels wide and 8 rows high.
   Sprites are put into the window buffer before it goes out, so nothing
   flickers.
5. **Lightning.**
   A flash draws the whole view at full brightness at once, which takes
   about two frames, as a real flash would stop the eye.
   It then fades in three dithered steps to black.
   Each step is spread over several frames, and tiles that are black in the
   picture are skipped.
   The tile pictures of every fade step are prepared at build time.
6. **Tile writes with two `OUTI` a row.**
   A tile is two bytes wide.
   The fade writes a tile row with `OUTI`, `OUTI`, `INC C` and `LD B,n`:
   17 states a byte, with no other memory access.

The torch shrinks as its oil runs out.
A smaller light is also a cheaper frame.

## The world

The world is 512 by 512 tiles of 8 by 8 pixels: 8 screens wide and 18
high.
It is stored as a map of 64 by 64 chunks, one byte each, and up to 256
chunk templates of 8 by 8 tiles, four bits a tile.
That is 12 KB for about 140 screens.
Floors and walls are one tile thick, so about four floors fit on a screen.
The start is at the bottom, in the mines; above them come the cisterns, the
catacombs and the ruins under the sky.
Lightning is brighter and more frequent nearer the top.

Each template has standard openings: a door three tiles high in the middle
of a side wall, and a ladder shaft at the top or the bottom.
Chunks that share an edge therefore always join.
The generator, `//gen`, lays a maze over the chunk map, picks a template for
each chunk whose openings match, and checks that every stone and the altar
can be reached from the start.

Twelve halls of 4 by 2 chunks hold the stones and their guardians.
The surface has ruins under the open sky.

Enemies and small items come from spawn points in the templates.
A hash of the chunk position and its depth decides what appears there.
A bit per chunk records that its enemies were beaten or its item taken.
Weapons and the stones are placed by the generator in a list.

Four themes give the regions their look: ruins, catacombs, cisterns and
mines.

## Language

The whole game is written in assembly, the rules as well as the drawing.
Only the assembler and the linker of SDCC are used.

## The parts

| Directory | Contents |
|-----------|----------|
| `gen`     | The world generator and all pictures, in Rust. It writes the data as assembly. |
| `game`    | The game, all in HD64180 assembly for sdasz80. |
| `harness` | Runs the game on the simulator's CPU without a ROM, for the tests. |
| `tools`   | Small build tools. |

## Weapons

Each weapon is a row of a table: how it attacks, its damage, its reload
time, its range or speed, and flags for gravity, piercing, bouncing,
returning, exploding and burning.

## Enemies

Enemies range from a rat, smaller than the hero, to guardians four times
as wide and four times as high.
Each kind is a row of a table: size, hit points, speed, damage and
behavior (walker, flier, hopper, climber, shooter, guardian).
