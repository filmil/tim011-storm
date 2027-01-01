# SPDX-License-Identifier: Apache-2.0

"""Builds CP/M programs for the HD64180 from assembly, with sdasz80."""

_SDAS = "@sdcc//:bin/sdasz80"
_SDLD = "@sdcc//:bin/sdldz80"

def _stem(path):
    return path.split("/")[-1].split(":")[-1].rsplit(".", 1)[0]

def z80_com(name, srcs, incs = [], **kwargs):
    """A CP/M program, `name`.com, loaded at 100h.

    Args:
      name: the program name.
      srcs: assembly sources for sdasz80. The first one fixes the order of
        the areas and starts at 100h.
      incs: files the sources include; they are put next to each source.
      **kwargs: passed to the final rule.
    """
    rels = []
    for src in srcs:
        stem = _stem(src)
        native.genrule(
            name = "{}_{}_rel".format(name, stem),
            srcs = [src] + incs,
            outs = ["{}_obj/{}.rel".format(name, stem), "{}_obj/{}.lst".format(name, stem)],
            cmd = " ".join(
                ["D=$(RULEDIR)/{}_obj && mkdir -p $$D &&".format(name)] +
                ["cp $(execpath {}) $$D/{}.s &&".format(src, stem)] +
                ["cp $(execpath {}) $$D/ &&".format(i) for i in incs] +
                ["$(execpath {}) -plosgffw $$D/{s}.rel $$D/{s}.s".format(_SDAS, s = stem)],
            ),
            tools = [_SDAS],
        )
        rels.append(":{}_obj/{}.rel".format(name, stem))

    # The linker places the areas one after the other in the order in which
    # the first source names them, from the absolute header at 100h.
    native.genrule(
        name = name + "_ihx",
        srcs = rels,
        outs = [name + ".ihx", name + ".map"],
        cmd = " ".join([
            "$(execpath {})".format(_SDLD),
            "-n -m -w -i",
            "-b _HEADER=0x100",
            "-b _CODE=0x104",
            "$(execpath {}.ihx)".format(name),
            "$(SRCS)",
        ]),
        tools = [_SDLD],
    )
    native.genrule(
        name = name,
        srcs = [name + ".ihx"],
        outs = [name + ".com"],
        cmd = "$(execpath //tools:ihx2com) $< $@",
        tools = ["//tools:ihx2com"],
        **kwargs,
    )
