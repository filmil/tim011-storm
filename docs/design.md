# Design of Oluja

Oluja is a platformer for the TIM-011.
A small hero with a torch climbs from the bottom of a deep dark world to the
ruins on top, where a thunderstorm rages.
On the way the hero collects the twelve thunder stones.
With all twelve, the gate to the altar on the surface opens.
The game is won at the altar.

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

When the camera goes along with the hero, the light stays where it is on the
screen.
Then nothing beside it has to be erased, and a frame is a sixth cheaper.

Up to five sprites can be in the light: the hero, its knife and three
enemies.
A page with a byte for each screen row tells which sprites are in that row.

Later the torch will shrink as its oil runs out.
A smaller light is also a cheaper frame.

## The world

The world is 192 by 256 tiles of 8 by 8 pixels: three screens wide and
about nine high.
It is stored as a map of chunks, one byte each, and up to 256 chunk
templates of 8 by 8 tiles, four bits a tile.
A room is a chunk.
Floors and walls are one tile thick, so about four floors fit on a screen.
The world has about 230 rooms; the rest is rock.

It has four regions, each three screens wide and two high: the mines at the
bottom, then the cisterns, the catacombs and the ruins under the sky.
The start is at the bottom, and the altar is in the middle of the surface.

One must be able to find the way.
So the generator, `//gen`, plans each region like this:

* One main way goes from its bottom to its top, 24 to 34 rooms long.
* Three halls of 4 by 2 chunks hold the stones, and later their guardians.
* A side way of at most three rooms leads from the main way to each hall.
* There is no dead end without a stone.
* The first stone is at most five rooms and its hall from the start.

Each template has standard openings: a door three tiles high in the middle
of a side wall, and a ladder shaft at the top or the bottom.
Chunks that share an edge therefore always join.
The generator picks a template for each room whose openings match, and its
tests check that the hero can reach every stone, and cannot pass the gate.

The generator places the enemies and the stones, in lists.

Four themes give the regions their look: ruins, catacombs, cisterns and
mines.

## Finding the way

* The status line shows an arrow: how to leave this room for the nearest
  stone, and for the altar when the gate is open.
  A search over the rooms works the arrows out for all rooms when a stone is
  taken.
* Almost every room has a torch on its wall.
  It lights when the hero comes, and is seen in the dark from then on.
  The stones glow in the dark too, and are seen from far away.
* M shows a map of the rooms that the hero has seen.
* Lightning strikes a second after a stone is taken.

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

## Danger

The hero has eight hearts.
An enemy, spikes or thorns cost one, and throw the hero up a little.
Nothing can hurt it again for 45 frames, almost two seconds.

* A stone fills all hearts.
* Every fourth enemy that is beaten gives one heart back.
* Without a heart the hero dies, and wakes where it took the last stone, or
  at the start.
  It keeps its stones, and the enemies that it has beaten stay beaten.
  The end page shows the number of deaths.

| Enemy | What it does | Hits |
|-------|--------------|------|
| Rat | Walks on its floor, and turns at walls and edges | 1 |
| Bat | Flies to and fro, and toward the hero | 1 |
| Spider | Hangs under the ceiling, drops when the hero comes under it, and climbs up again | 2 |

There are about 80 enemies.
None waits within two rooms of the start, and there are more of them higher
up.
Those near the hero are awake, six at most.
The others do not move, and cost no time.

The knife reaches eight pixels before the hero, and not behind it.
It is out for six frames, and can strike again after thirteen.

## What comes next

* A guardian for each stone.
* More weapons: each will be a row of a table, with its damage, its reload
  time and its range.
* Oil for the torch.
