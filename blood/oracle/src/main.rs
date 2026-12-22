//! Writes what the Rust code gives into Blood constants, for the tests of the port to compare
//! with. Constants, not files: a test that reads no file is not run again while nothing changed.
//!
//!     cargo run --release        # in blood/oracle
//!
//! One module writes the goldens of one Blood package part.

mod files;
mod kit;
mod model;
mod writer;

fn main() -> std::io::Result<()> {
    files::write()?;
    model::write()?;
    kit::write()
}
