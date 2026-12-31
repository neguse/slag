//! Runs `slagc` in a folder with some files.

use std::path::PathBuf;
use std::process::Command;

pub struct Done {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// A folder of its own for each test, because tests run at the same time.
/// No two tests of this crate may ask for the same name, or one finds the files of the other.
pub fn folder(test: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    dir
}

pub fn slagc(dir: &PathBuf, args: &[&str]) -> Done {
    let done = Command::new(env!("CARGO_BIN_EXE_slagc"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    Done {
        code: done.status.code().unwrap(),
        out: String::from_utf8_lossy(&done.stdout).into(),
        err: String::from_utf8_lossy(&done.stderr).into(),
    }
}
