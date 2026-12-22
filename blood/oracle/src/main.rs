//! Writes what the Rust code gives into Blood constants, for the tests of the port to compare
//! with. Constants, not files: a test that reads no file is not run again while nothing changed.
//!
//!     cargo run --release        # in blood/oracle
//!
//! One module writes the goldens of one Blood package part.

mod calls;
mod commands;
mod files;
mod kit;
mod mcp;
mod model;
mod random;
mod read_model;
mod song_text;
mod writer;

use std::process::ExitCode;

fn main() -> ExitCode {
    // The bridge talks on stdin and stdout, so its goldens come from a process of its own.
    if std::env::args().nth(1).as_deref() == Some(mcp::BRIDGE) {
        return tabslinger_mcp::run_bridge();
    }
    if std::env::args().nth(1).as_deref() == Some("app") {
        mcp::serve_app(&std::env::args().nth(2).expect("the path of a socket"));
    }
    match write() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("oracle: {error}");
            ExitCode::FAILURE
        }
    }
}

fn write() -> std::io::Result<()> {
    calls::write()?;
    commands::write()?;
    files::write()?;
    kit::write()?;
    mcp::write()?;
    model::write()?;
    read_model::write()
}
