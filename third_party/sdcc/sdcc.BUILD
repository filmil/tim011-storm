# SPDX-License-Identifier: Apache-2.0
#
# The build file laid over the SDCC binary release.
# SDCC is GPL-2.0 with the runtime exception; see share/sdcc/doc in the
# release. This repository only runs it and links none of its libraries.

package(default_visibility = ["//visibility:public"])

exports_files([
    "bin/sdcc",
    "bin/sdasz80",
    "bin/sdldz80",
])

filegroup(
    name = "tools",
    srcs = [
        "bin/sdasz80",
        "bin/sdcc",
        "bin/sdcpp",
        "bin/sdldz80",
    ] + glob(["libexec/**"]) + glob(["share/sdcc/include/z180/**"]),
)
