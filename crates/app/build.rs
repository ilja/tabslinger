//! Puts the git commit in the build, for the About box and `--version`.

use std::process::Command;

fn main() {
    let commit = git(&["rev-parse", "--short=10", "HEAD"]);
    println!(
        "cargo::rustc-env=TABSLINGER_COMMIT={}",
        commit.as_deref().unwrap_or("unknown")
    );
    // The head log changes with every commit and checkout.
    if let Some(log) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        println!("cargo::rerun-if-changed={log}");
    }
    println!("cargo::rerun-if-changed=build.rs");
}

/// What a git command prints; None without git or a repository.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output
        .status
        .success()
        .then(|| text.trim().to_string())
        .filter(|text| !text.is_empty())
}
