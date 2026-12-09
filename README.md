# agsl2rs

Translates the AGSL shaders of the legendary Porsche app themes (`paf-themes`, `resources/agsl`) into Rust for the
[pixshade](https://github.com/FusumaLabs/pixshade) crate: one source for the CPU and rust-gpu.

| file | what |
|---|---|
| `agsl2rs.py` | the typed AGSL to Rust translator (scalars, vec2-4, mat2-3, overloads, out params, loops, swizzles) |
| `compose.py` | finds the helper files each AGSL program needs |
| `spec.py` | what the Kotlin fed each program (colours, params, weather) and how it becomes an effect |
| `emit_themes.py OUT` | writes `src/shaders/th_*.rs`, `th_groups.rs` and registers them in pixshade |
| `gen_glsl.py OUT` | writes `crates/pixshade-math/src/glsl.rs` (the GLSL builtins as a trait) |
| `mission_tracks.py OUT` | writes the Mission S circuits as constants |
| `sheet.py THEME` | renders a contact sheet of a theme (needs pixshade's `sheet` example) |

Run from this directory: `python3 emit_themes.py ~/Projects/pixshade/src/shaders`, then in pixshade `cargo fmt --all`,
`just kernels`. Python because it was written to get the port done; the house rule is Nushell and Rust, so a rewrite in
Rust is the next step if this is to live on.
