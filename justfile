set shell := ["nu", "-c"]

default:
    @just --list

# Build the binary.
build:
    cargo build --release

# Format.
fmt:
    cargo fmt --all

# Lints, as strict as CI.
clippy:
    cargo clippy --all-targets -- -D warnings

# Rust tests.
test:
    cargo test

# Nushell script tests.
test-nu:
    nu scripts/tests/run_all.nu

# The gate before every commit.
check-all: fmt clippy test test-nu

# Regenerate the legendary-theme effects into a pixshade checkout (PIXSHADE_DIR, AGSL_ROOT).
themes:
    nu scripts/agsl2rs.nu themes

# Does every AGSL main of the app still translate?
check-agsl:
    nu scripts/agsl2rs.nu check

# Install the binary.
install:
    cargo install --path . --locked
