//! `fastrsc.backbone.importer.NameChooser`: who names an imported character (design §9): the person importing it,
//! by default under its old name. The hosting UI will ask; until it exists, [`prompt`] asks on a console.

use crate::import_policy::Candidate;
use std::io::{BufRead, Write};

pub trait NameChooser {
    /// The name to import `c` under, or none to give the account up. `refused`: why the name chosen last was refused
    /// (taken, or against the name rules); none on the first ask.
    fn choose(&mut self, c: &Candidate, refused: Option<&str>) -> Option<String>;
}

impl<F: FnMut(&Candidate, Option<&str>) -> Option<String>> NameChooser for F {
    fn choose(&mut self, c: &Candidate, refused: Option<&str>) -> Option<String> {
        self(c, refused)
    }
}

/// The old name, and nothing else: a refused old name gives the account up.
pub fn old_name(c: &Candidate, refused: Option<&str>) -> Option<String> {
    if refused.is_none() { Some(c.username.clone()) } else { None }
}

/// The name chooser that asks on `out` and reads a line from `input`.
pub struct Prompt<R: BufRead, W: Write> {
    input: R,
    out: W,
}

/// Asks on `out` and reads a line from `input`: an empty line takes the old name, the end of input gives the
/// account up.
pub fn prompt<R: BufRead, W: Write>(input: R, out: W) -> Prompt<R, W> {
    Prompt { input, out }
}

impl<R: BufRead, W: Write> Prompt<R, W> {
    pub fn into_out(self) -> W {
        self.out
    }
}

/// `BufferedReader.readLine`: a line ended by `\n`, `\r` or `\r\n`, without it; none at the end of input.
fn read_line(input: &mut impl BufRead) -> std::io::Result<Option<String>> {
    let mut bytes = Vec::new();
    loop {
        let buf = input.fill_buf()?;
        if buf.is_empty() {
            return Ok(if bytes.is_empty() { None } else { Some(String::from_utf8_lossy(&bytes).into_owned()) });
        }
        match buf.iter().position(|&b| b == b'\n' || b == b'\r') {
            Some(at) => {
                let cr = buf[at] == b'\r';
                bytes.extend_from_slice(&buf[..at]);
                input.consume(at + 1);
                if cr {
                    let next = input.fill_buf()?;
                    if next.first() == Some(&b'\n') {
                        input.consume(1);
                    }
                }
                return Ok(Some(String::from_utf8_lossy(&bytes).into_owned()));
            }
            None => {
                let n = buf.len();
                bytes.extend_from_slice(buf);
                input.consume(n);
            }
        }
    }
}

impl<R: BufRead, W: Write> NameChooser for Prompt<R, W> {
    fn choose(&mut self, c: &Candidate, refused: Option<&str>) -> Option<String> {
        // A console that cannot be written or read is the import's end: UncheckedIOException, as Java's.
        if let Some(refused) = refused {
            writeln!(self.out, "  {refused}. Choose another.").expect("the console writes");
        }
        write!(self.out, "{} #{} {}, name [{}]: ", c.source_server, c.source_account, c.username, c.username)
            .expect("the console writes");
        self.out.flush().expect("the console writes");
        let line = read_line(&mut self.input).expect("the console reads");
        match line {
            None => {
                writeln!(self.out).expect("the console writes");
                None
            }
            Some(line) if fastrsc_java::string::is_blank(&line) => Some(c.username.clone()),
            Some(line) => Some(fastrsc_java::string::strip(&line).to_string()),
        }
    }
}
