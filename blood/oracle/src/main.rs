//! Writes what the Rust code gives into Blood constants, for the tests of the port to compare
//! with. Constants, not files: a test that reads no file is not run again while nothing changed.
//!
//!     cargo run --release        # in blood/oracle
//!
//! One module writes the goldens of one Blood package part.

mod commands;
mod model;
mod random;
mod song_text;
mod writer;

fn main() -> std::io::Result<()> {
    model::write()?;
    commands::write()
}
