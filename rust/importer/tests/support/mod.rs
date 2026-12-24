//! What the importer's tests share, as the Java tests' fixtures give it: the deployment's Postgres (`pg`), upstream's
//! databases (`upstream`, on `maria_db` for MySQL), `ImporterTest`'s seeds and shapes (`importer_test`), the data
//! root (`inputs`, the world's tests'), and a temporary directory per test.

#![allow(dead_code)]

#[path = "../../../backbone/tests/common/mod.rs"]
pub mod common;
pub mod exports;
pub mod importer_test;
#[path = "../../../world/tests/common/mod.rs"]
pub mod inputs;
pub mod maria_db;
pub mod mysql_importer_test;
pub mod pg;
pub mod upstream;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static DIRS: AtomicU32 = AtomicU32::new(0);

/// JUnit's `@TempDir`: a directory of the test's own, removed with everything in it when the test ends.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        let dir = std::env::temp_dir().join(format!(
            "fastrsc-importer-test-{}-{}",
            std::process::id(),
            DIRS.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the test's directory");
        TempDir(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn resolve(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
