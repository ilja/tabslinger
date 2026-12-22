//! Writes what the Rust code gives into Blood constants, for the tests of the port to compare
//! with. Constants, not files: a test that reads no file is not run again while nothing changed.
//!
//!     cargo run --release                          # in blood/oracle
//!     cargo run --release -- layouts DIR COUNT     # layout dumps of COUNT random songs
//!     cargo run --release -- time                  # how fast the Rust engraver is
//!
//! One module writes the goldens of one Blood package part.

mod engrave;
mod files;
mod model;
mod random_song;
mod writer;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [command, directory, count] = &args[..]
        && command == "layouts"
    {
        let count = count.parse().expect("how many random songs");
        return engrave::write_dumps(directory.as_ref(), count);
    }
    if args == ["time"] {
        engrave::measure();
        return Ok(());
    }
    files::write()?;
    model::write()?;
    engrave::write()
}
