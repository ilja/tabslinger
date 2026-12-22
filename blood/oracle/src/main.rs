//! Writes what the Rust code gives into Blood constants, for the tests of the port to compare
//! with. Constants, not files: a test that reads no file is not run again while nothing changed.
//!
//!     cargo run --release        # in blood/oracle
//!
//! One module writes the goldens of one Blood package part.

mod mcp;
mod model;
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
    match model::write().and_then(|()| mcp::write()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("oracle: {error}");
            ExitCode::FAILURE
        }
    }
}
