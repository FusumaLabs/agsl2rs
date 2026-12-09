# agsl2rs

Translates AGSL (Android's shader language, GLSL-flavoured) to Rust that runs on the CPU as plain code and compiles with
[rust-gpu](https://github.com/Rust-GPU/rust-gpu) for the GPU. It was written to bring the shader themes of the Porsche
app into [pixshade](https://github.com/FusumaLabs/pixshade), and it also translates any single shader.

A typed translator, not a text rewrite: scalars, `vec2`-`vec4`, `mat2`/`mat3`, `int`/`bool`, functions with `out` and
`inout`, overloads, consts, uniform arrays, loops, ternaries, swizzles (also assigned), `child.eval()`. Scalars are
splatted where GLSL broadcasts, ints converted where GLSL converts, and anything unknown stops the run with
`file:line: message`.

## The command line

```sh
cargo install --path . --locked      # or: just install

agsl2rs translate -m sky sky.agsl            # one shader to a Rust module on stdout
agsl2rs translate helpers.agsl main.agsl     # helpers first, the file with main last
agsl2rs check --agsl <app>/resources/agsl    # every main of the app translates?
agsl2rs themes --agsl <app>/resources/agsl --pixshade ~/Projects/pixshade
agsl2rs tracks --kotlin MissionSTrackData.kt --out th_missions_tracks.rs
```

`translate` writes `pub mod <name>` with a `U` struct of the uniforms the code reads, the consts, and the functions;
`main` becomes `main_(uni_: &U, fc: Vec2) -> Vec4`. The output uses `pixshade_math::glsl` (the GLSL builtins as one trait).

`themes` is the pixshade generator: it reads `themes.toml` (what the app's Kotlin fed each program, and how each becomes
an effect), finds the helper files every `main` needs, and writes `src/shaders/th_*.rs`, `src/th_groups.rs` and the
registration (`// @themes:` blocks) into a pixshade checkout. Run `cargo fmt --all` there afterwards.

## From Nushell

```sh
nu scripts/agsl2rs.nu themes                 # regenerate into $PIXSHADE_DIR (default ~/Projects/pixshade)
nu scripts/agsl2rs.nu check [main]           # translate every main (or one)
nu scripts/agsl2rs.nu translate -m sky sky.agsl
```

Paths come from `AGSL_ROOT`, `PIXSHADE_DIR`, `MISSION_TRACKS_KT`, else the usual places under `$HOME`;
`AGSL2RS_BIN` runs an installed binary instead of `cargo run`.

## The spec

`themes.toml`: `[values]` (the `{{NAME}}` placeholders Kotlin fills), `[inline]`, `[compose_extra]`, `[defines]`,
`[groups]` (gallery group per effect), then `[[theme]]` with `[[theme.program]]`: main file, kind (`gen` background,
`post` foreground, `lib` helper), the theme's own colours and uniforms as Rust expressions over `c: &Ctx`, `variant`s,
`pre`, `bake` (textures the app bakes once, computed where they are read). What Kotlin computes from the interface or the
clock is fixed there: a two minute day, clear weather, six tiles.

## Development

`just check-all` (fmt, clippy `-D warnings`, Rust tests, Nushell tests). The corpus tests need the app's AGSL directory
and are skipped without it. The output for the 57 programs of the app is byte-identical to the Python prototype this
replaced.

MIT.
