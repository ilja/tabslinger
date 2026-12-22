//! Builds `blood/instrument` into a static library. Needs the `blood` compiler on the PATH.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    let package = PathBuf::from(env("CARGO_MANIFEST_DIR")).join("../instrument");
    let out = PathBuf::from(env("OUT_DIR"));
    let status = Command::new("blood")
        .arg("--db")
        .arg(out.join("store"))
        .args(["build", ".", "--emit", "staticlib", "-o"])
        .arg(out.join("libinstrument.a"))
        .current_dir(&package)
        .status()
        .expect("the blood compiler on the PATH");
    assert!(status.success(), "blood could not build the instrument");
    println!("cargo:rerun-if-changed={}", package.display());
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=instrument");
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("cargo sets {name}"))
}
