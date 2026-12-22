//! What `blood/pdf` is compared with.
//!
//!     cargo run --release --bin pdf        # in blood/oracle
//!
//! It writes constants into `blood/pdf`, and for `blood/pdf-check`, which reads the whole fonts,
//! files into `target/pdf`.

mod cases;
mod check_files;
mod golden;
mod scores;
mod shapes;
mod unicode_data;

#[path = "../writer.rs"]
mod writer;

// The sources of `crates/tabslinger-pdf` themselves, whose parts are private there.
#[path = "../../../../crates/tabslinger-pdf/src/fonts.rs"]
mod fonts;
#[expect(dead_code, reason = "the names of the papers are for the app")]
#[path = "../../../../crates/tabslinger-pdf/src/sheets.rs"]
mod sheets;

fn main() -> std::io::Result<()> {
    let blood = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    unicode_data::write(&blood.join("pdf/unicode_data.blood"))?;
    golden::write()?;
    let files = blood.join("oracle/target/pdf");
    check_files::write(&files)?;
    scores::write(&files)
}
