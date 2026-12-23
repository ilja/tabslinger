//! Writes what the Rust code gives into Blood constants, for the tests of the port to compare
//! with. Constants, not files: a test that reads no file is not run again while nothing changed.
//!
//!     cargo run --release                          # in blood/oracle
//!     cargo run --release -- layouts DIR COUNT     # layout dumps of COUNT random songs
//!     cargo run --release -- time                  # how fast the Rust engraver is
//!
//! One module writes the goldens of one Blood package part.

mod app;
mod app_lens;
mod calls;
mod commands;
mod editor;
mod engrave;
mod files;
mod kit;
mod mcp;
mod model;
mod random;
mod random_song;
mod read_model;
mod song_text;
mod sound;
mod writer;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        // The bridge talks on stdin and stdout, so its goldens come from a process of its own.
        [mcp::BRIDGE, ..] => return tabslinger_mcp::run_bridge(),
        ["app", socket] => mcp::serve_app(socket),
        ["layouts", directory, count] => {
            let count = count.parse().expect("how many random songs");
            engrave::write_dumps(directory.as_ref(), count)
        }
        ["time"] => {
            engrave::measure();
            Ok(())
        }
        _ => write(),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("oracle: {error}");
            ExitCode::FAILURE
        }
    }
}

fn write() -> std::io::Result<()> {
    app::write()?;
    app_lens::write()?;
    calls::write()?;
    commands::write()?;
    engrave::write()?;
    editor::write()?;
    files::write()?;
    kit::write()?;
    mcp::write()?;
    model::write()?;
    read_model::write()?;
    sound::write()
}
