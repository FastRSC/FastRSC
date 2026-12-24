//! The packet filter's two files in a data root on disk.

use super::packet_filter::{ListRead, Lists};
use fastrsc_java::string;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// `ipbans.txt` and `ipmutes.txt` in the data root, upstream's working directory.
pub struct DiskLists {
    data_root: PathBuf,
}

impl DiskLists {
    pub fn new(data_root: PathBuf) -> DiskLists {
        DiskLists { data_root }
    }

    fn lines(&self, name: &str) -> std::io::Result<Vec<String>> {
        let text = fs::read_to_string(self.data_root.join(name))?;
        Ok(string::lines(&text).into_iter().map(str::to_string).collect())
    }
}

impl Lists for DiskLists {
    fn path(&self, name: &str) -> String {
        self.data_root.join(name).display().to_string()
    }

    fn read(&self, name: &str) -> Result<ListRead, String> {
        let file = self.data_root.join(name);
        match fs::OpenOptions::new().write(true).create_new(true).open(&file) {
            Ok(_) => {
                let at = std::path::absolute(&file).unwrap_or(file);
                return Ok(ListRead::Created(at.display().to_string()));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
        self.lines(name).map(ListRead::Lines).map_err(|e| e.to_string())
    }

    fn has(&self, name: &str, is: &dyn Fn(&str) -> bool) -> bool {
        self.lines(name).is_ok_and(|lines| lines.iter().any(|line| is(line)))
    }

    fn append(&self, name: &str, temp: &str, line: &str) -> Result<(), String> {
        let (file, temp) = (self.data_root.join(name), self.data_root.join(temp));
        (|| {
            fs::copy(&file, &temp)?;
            let mut out = fs::OpenOptions::new().append(true).open(&temp)?;
            out.write_all(line.as_bytes())?;
            out.write_all(b"\n")?;
            drop(out);
            fs::rename(&temp, &file)
        })()
        .map_err(|e: std::io::Error| e.to_string())
    }

    fn without(&self, name: &str, temp: &str, drop: &dyn Fn(&str) -> bool) -> Result<(), String> {
        let (file, temp) = (self.data_root.join(name), self.data_root.join(temp));
        (|| {
            let mut kept = String::new();
            for line in self.lines(name)? {
                if !drop(&line) {
                    kept.push_str(&line);
                    kept.push('\n');
                }
            }
            fs::write(&temp, kept)?;
            fs::rename(&temp, &file)
        })()
        .map_err(|e: std::io::Error| e.to_string())
    }
}
