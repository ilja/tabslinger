//! Builds `blood/instrument` and `blood/sound-check` into static libraries. Needs the `blood`
//! compiler on the PATH.

use std::path::PathBuf;
use std::process::Command;

/// Each library has a runtime of its own, so the names of one of them get a prefix.
const LIBRARIES: [(&str, &[&str]); 2] = [
    ("instrument", &[]),
    ("sound_check", &["--rt-prefix", "sound_check"]),
];
/// The packages the libraries are made of.
const SOURCES: [&str; 4] = ["core", "instrument", "sound", "sound-check"];

fn main() {
    let blood = PathBuf::from(env("CARGO_MANIFEST_DIR")).join("..");
    let out = PathBuf::from(env("OUT_DIR"));
    for (library, names) in LIBRARIES {
        let status = Command::new("blood")
            .arg("--db")
            .arg(out.join("store"))
            .args(["build", library, "--emit", "staticlib", "-o"])
            .arg(out.join(format!("lib{library}.a")))
            .args(names)
            .current_dir(&blood)
            .status()
            .expect("the blood compiler on the PATH");
        assert!(status.success(), "blood could not build {library}");
        println!("cargo:rustc-link-lib=static={library}");
    }
    for package in SOURCES {
        println!("cargo:rerun-if-changed={}", blood.join(package).display());
    }
    println!("cargo:rustc-link-search=native={}", out.display());
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("cargo sets {name}"))
}
