#!/usr/bin/env nu
# ── agsl2rs · scripts ─────────────────────────────────────────────────
# Drives the `agsl2rs` binary: regenerate the app-theme effects of a pixshade checkout, check that every AGSL
# program of the app still translates, translate a file. The binary is `target/release/agsl2rs` (built on demand) or the
# one on PATH when AGSL2RS_BIN is set.
#
#   nu scripts/agsl2rs.nu themes                 # regenerate into ~/Projects/pixshade
#   nu scripts/agsl2rs.nu check                  # every main translates?
#   nu scripts/agsl2rs.nu translate shader.agsl  # one file to Rust on stdout

const DEFAULT_AGSL = "Projects/paf-themes/core/ui-components/porsche-design-system/global/src/main/resources/agsl"

export def repo-root [] { $env.FILE_PWD | path dirname }

# The app's AGSL directory: AGSL_ROOT, else the usual place under $HOME.
export def agsl-root [] {
    $env.AGSL_ROOT? | default ($env.HOME | path join $DEFAULT_AGSL)
}

# The pixshade checkout: PIXSHADE_DIR, else ~/Projects/pixshade.
export def pixshade-dir [] {
    $env.PIXSHADE_DIR? | default ($env.HOME | path join Projects pixshade)
}

# The command line that runs the binary with `args`.
export def run-args [args: list<string>] {
    let root = (repo-root)
    ["run" "--release" "--quiet" "--manifest-path" ($root | path join Cargo.toml) "--" ...$args]
}

def --wrapped agsl2rs [...args: string] {
    if ($env.AGSL2RS_BIN? | is-not-empty) {
        ^$env.AGSL2RS_BIN ...$args
    } else {
        ^cargo ...(run-args $args)
    }
}

# Regenerate the app-theme effects (th_*.rs, th_groups.rs, the registration) into a pixshade checkout.
def "main themes" [] {
    let root = (repo-root)
    agsl2rs themes --agsl (agsl-root) --pixshade (pixshade-dir) --spec ($root | path join themes.toml)
    cd (pixshade-dir)
    ^cargo fmt --all
}

# Check that every AGSL main of the app translates (optionally only one, relative to the AGSL directory).
def "main check" [main?: string] {
    let root = (repo-root)
    let base = ["check" "--agsl" (agsl-root) "--spec" ($root | path join themes.toml)]
    if ($main | is-empty) { agsl2rs ...$base } else { agsl2rs ...$base $main }
}

# Translate AGSL files (helpers first, the one with main last) to a Rust module on stdout.
def "main translate" [--module (-m): string = "shader", ...files: path] {
    agsl2rs translate --module $module ...($files | each {|f| $f | path expand })
}

def main [] {
    print "agsl2rs scripts: themes | check | translate. See the header of this file."
}
