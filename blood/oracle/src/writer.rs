//! Blood source with constants.

use std::fmt::Write;
use std::path::Path;
use std::{fs, io};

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

    /// `const NAME: [str; N]`.
    pub fn strings(&mut self, name: &str, values: &[String]) {
        let count = values.len();
        writeln!(self.source, "\nconst {name}: [str; {count}] = [").expect("a string");
        for value in values {
            writeln!(self.source, "    {},", quoted(value)).expect("a string");
        }
        self.source.push_str("]\n");
    }

    /// `const NAME: [u32; N]`, sixteen in a line.
    pub fn numbers(&mut self, name: &str, about: &str, values: &[u32]) {
        let count = values.len();
        write!(
            self.source,
            "\n/// {about}\nconst {name}: [u32; {count}] = ["
        )
        .expect("a string");
        for (index, value) in values.iter().enumerate() {
            let before = if index % 16 == 0 { "\n    " } else { " " };
            write!(self.source, "{before}{value},").expect("a string");
        }
        self.source.push_str("\n]\n");
    }

    /// Writes `path`, which counts from the `blood` directory.
    pub fn save(&self, path: &str) -> io::Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path);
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
