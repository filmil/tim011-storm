# Oluja

[![Test](https://github.com/filmil/tim011-storm/actions/workflows/test.yml/badge.svg)](https://github.com/filmil/tim011-storm/actions/workflows/test.yml)
[![Tag and Release](https://github.com/filmil/tim011-storm/actions/workflows/tag-and-release.yml/badge.svg)](https://github.com/filmil/tim011-storm/actions/workflows/tag-and-release.yml)

Oluja ("storm") is a platformer for the TIM-011, a CP/M computer from the
Mihajlo Pupin Institute in Belgrade.
A small hero with a torch climbs a deep, dark world during a thunderstorm.
Lightning shows the whole screen for a moment, and then it fades to dark.

The game is written in HD64180 assembly and runs at 25 frames a second.

## Play it

The help shows the version of a release.
Other builds say "NOT A RELEASE" there.

Each release has two files:

| File | What it is |
|------|------------|
| `oluja.img` | A boot diskette that starts the game when the computer is switched on |
| `oluja.com` | The game alone, to copy to a CP/M diskette of your own |

Put `oluja.img` in the [TIM-011 simulator](https://www.hdlfactory.com/tim-011/simulator/),
or in a FlashFloppy drive on a real TIM-011, and switch the computer on.
The game starts after the system has loaded, in about 30 seconds.

The game opens with a help screen that explains the goal and the keys.
Press H in the game to see it again.
The arrow keys walk and climb, and Space jumps.
M shows a map of the rooms you have seen.
The arrow on the status line shows the way to the next stone.
F or Return strikes with the knife.
Rats, bats and spiders wait in the dark, and spikes hurt too.
A stone makes you well, and after a death you wake where you took the last
one.

## Build it

```
bazel build //game:oluja //disk:oluja_img
bazel test //...
```

The files are `bazel-bin/game/oluja.com` and `bazel-bin/disk/oluja.img`.

## Layout

| Directory | What is in it |
|-----------|---------------|
| `game` | The game |
| `gen` | Makes the world and the pictures |
| `disk` | Makes the boot diskette, and tests that it starts the game |
| `harness` | Runs the game on the simulator's CPU, for tests and pictures |
| `tools` | Host tools for the build |
| `build` | Bazel rules for the assembler |
| `third_party` | Files of others: the compiler and the boot diskette |
| `docs` | The design |

## The boot diskette

`oluja.img` is a copy of the TIM-011 boot diskette with CompactFlash
support, from the [TIM-011 resources](https://blog.8bitchip.info/tim011-resources/),
with the game added.
That diskette is not ours, and its license is not known.
See `third_party/tim011_boot_floppy/LICENSE`.
The test that starts the diskette uses the free ROMs of
[tim011-rom](https://github.com/filmil/tim011-rom).
