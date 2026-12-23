//! Blood source with constants.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// The `blood` directory, or the one that `ORACLE_OUT` names: `blood/check.sh` compares the two.
pub fn blood_dir() -> PathBuf {
    env::var_os("ORACLE_OUT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join(".."),
        PathBuf::from,
    )
}

/// A `.blood` file of golden constants.
pub struct Golden {
    source: String,
}

impl Golden {
    pub fn new(namespace: &str, about: &str) -> Self {
        Self {
            source: format!("/// {about} Written by `blood/oracle`.\nnamespace {namespace}\n"),
        }
    }

    /// `priv const NAME: [str; N]`.
    pub fn strings(&mut self, name: &str, values: &[String]) {
        let count = values.len();
        writeln!(self.source, "\npriv const {name}: [str; {count}] = [").expect("a string");
        for value in values {
            writeln!(self.source, "    {},", quoted(value)).expect("a string");
        }
        self.source.push_str("]\n");
    }

    /// Writes `path`, which counts from the `blood` directory.
    pub fn save(&self, path: &str) -> io::Result<()> {
        let path = blood_dir().join(path);
        fs::create_dir_all(path.parent().expect("a file in a directory"))?;
        fs::write(path, &self.source)
    }
}

/// A Blood string literal: `$` starts an interpolation, so it is doubled.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '$' => out.push_str("$$"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => write!(out, "\\u{{{:x}}}", c as u32).expect("a string"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
