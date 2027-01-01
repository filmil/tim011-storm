# Instructions

Read README.md first.
It says what this repository is for and how it is laid out.
`docs/design.md` says how the game works.

`AGENTS.md` is the canonical instruction file.
`CLAUDE.md` and `GEMINI.md` are symlinks to it.
Keep them symlinks.

# Rules for the code

* The game is in HD64180 assembly, for sdas.
* Host tools and tests are in Rust.
* Every script is a Bazel target.
* Every source file and build file starts with an SPDX license line.
* Every feature has a test.
* Downloads go under `//third_party/<name>`, with a `LICENSE` file that says
  where they come from.
* The boot diskette under `//third_party/tim011_boot_floppy` is not ours.
  Only the game's diskette may contain it.

# Verification

Run both before a push:

```
bazel build //...
bazel test //...
```

The build runs Clippy, with warnings as errors, and rustfmt on every Rust
target.
`bazel run //:buildifier` formats the build files.

# Git rules

* Commit titles follow the conventional commit format.
  `feat:` makes a minor release and `fix:` a patch release.
* After the first commit, all changes go through pull requests against
  `main`.
* Rebase; do not merge `main` into a branch.

# Writing rules

Write short declarative sentences in plain words.
Start every sentence on its own line in markdown.
Do not use em-dashes or en-dashes.
