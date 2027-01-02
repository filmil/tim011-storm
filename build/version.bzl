# SPDX-License-Identifier: Apache-2.0

"""The version of the game, which only a release has."""

def _version_impl(ctx):
    version = ctx.build_setting_value
    if version:
        parts = version.split(".")
        if len(parts) != 3 or not all([p.isdigit() and len(p) < 4 for p in parts]):
            fail("{} is not a version such as 1.2.3".format(version))
    out = ctx.actions.declare_file(ctx.label.name + ".txt")
    ctx.actions.write(out, version)
    return [DefaultInfo(files = depset([out]))]

version = rule(
    implementation = _version_impl,
    build_setting = config.string(flag = True),
    doc = "A file with the version from the command line, or an empty file.",
)
