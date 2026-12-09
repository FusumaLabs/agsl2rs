#!/usr/bin/env nu
# ── agsl2rs · test_agsl2rs.nu ───────────────────────────────────────

use std/assert
use runner.nu *
use ../agsl2rs.nu [agsl-root pixshade-dir run-args]

def "test paths: environment wins, else the usual place under HOME" [] {
    with-env {AGSL_ROOT: "/x/agsl"} { assert equal (agsl-root) "/x/agsl" }
    with-env {PIXSHADE_DIR: "/x/px"} { assert equal (pixshade-dir) "/x/px" }
    assert (agsl-root | str ends-with "resources/agsl")
}

def "test run: the binary runs from the repo manifest in release" [] {
    let a = (run-args [check])
    assert equal ($a | first 3) [run --release --quiet]
    assert equal ($a | last) check
    assert (($a | get 4) | str ends-with "Cargo.toml")
}

def "test translate: the binary turns a shader into a Rust module" [] {
    let f = (mktemp --suffix .agsl)
    "uniform float time;\nhalf4 main(float2 fc) { return half4(sin(time), 0.0, 0.0, 1.0); }\n" | save -f $f
    let out = (^cargo run --release --quiet --manifest-path ($env.FILE_PWD | path dirname | path dirname | path join Cargo.toml) -- translate --module t $f | complete)
    rm $f
    assert equal $out.exit_code 0
    assert ($out.stdout | str contains "pub mod t {")
    assert ($out.stdout | str contains "pub time: f32")
}

def main [] { run-tests }
