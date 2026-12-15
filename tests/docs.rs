//! Checks that the README states the same facts as the files it describes.
//!
//! Every stale claim this repository has had to correct was a number or a list
//! written out by hand in one place and changed in another. These tests read
//! both sides and compare them, so the drift fails CI instead of reaching a
//! reader.
//!
//! Offline and dependency-free: every file is embedded at compile time.

const README: &str = include_str!("../README.md");
const MANIFEST: &str = include_str!("../Cargo.toml");
const TOOLCHAIN: &str = include_str!("../rust-toolchain.toml");

/// The `rust-version` Cargo.toml declares, e.g. `1.100.1`.
///
/// Read by hand rather than through a TOML parser: the line has one fixed shape
/// in a manifest this repository controls, and a test that pins a documented
/// number should not need more machinery than the number.
fn declared_rust_version() -> &'static str {
    MANIFEST
        .lines()
        .find_map(|line| {
            line.strip_prefix("rust-version = \"")
                .and_then(|rest| rest.strip_suffix('"'))
        })
        .expect("Cargo.toml declares a rust-version")
}

/// Only the pinned toolchain is supported, so the manifest must not advertise
/// an older compiler that nothing builds with.
#[test]
fn the_rust_version_is_the_pinned_toolchain() {
    let version = declared_rust_version();
    let channel = format!("channel = \"{version}\"");
    assert!(
        TOOLCHAIN.lines().any(|line| line == channel),
        "rust-toolchain.toml does not pin {version}, the rust-version in \
         Cargo.toml; move both together"
    );
}

/// The badge at the top of the README hardcodes the Rust version, and nothing
/// else reads it. Bumping `rust-version` left it advertising the old one.
#[test]
fn the_readme_badge_names_the_declared_rust_version() {
    let version = declared_rust_version();
    let badge = format!("img.shields.io/badge/rust-{version}-");
    assert!(
        README.contains(&badge),
        "the README's Rust badge does not say {version}, the rust-version in \
         Cargo.toml; update the shields.io badge URL at the top of README.md"
    );
}

/// The Build section states the same version in prose.
#[test]
fn the_readme_build_section_names_the_declared_rust_version() {
    let version = declared_rust_version();
    let claim = format!("Requires Rust {version}+");
    assert!(
        README.contains(&claim),
        "the README's Build section does not say \"{claim}\", matching the \
         rust-version in Cargo.toml; update it"
    );
}
