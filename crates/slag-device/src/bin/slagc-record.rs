//! Does the work of `slagc`, and writes a case for each call into the folder in `SLAG_RECORD`.
//!
//! With it in the place of `slagc`, the conformance runner and any other script produce cases.

use slag::base::digest::digest;
use slag_cli::System;
use slag_device::{Bundle, Recorder};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

struct Process;

impl System for Process {
    fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }
    fn identity(&mut self, path: &str) -> String {
        let path = std::fs::canonicalize(path).unwrap_or_default();
        path.to_string_lossy().into_owned()
    }
    fn write(&mut self, path: &str, bytes: &[u8]) -> bool {
        std::fs::write(path, bytes).is_ok()
    }
    fn print(&mut self, bytes: &[u8]) {
        let _ = std::io::stdout().write_all(bytes);
    }
    fn print_error(&mut self, text: &str) {
        let _ = std::io::stderr().write_all(text.as_bytes());
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let work = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || {
            let mut recorder = Recorder::new(Process);
            let wanted = recorder.run(&args);
            let exit = wanted.exit;
            let mut bundle = Bundle::default();
            bundle.add(args, recorder.reads, wanted);
            let bytes = bundle.write();
            if let Some(folder) = std::env::var_os("SLAG_RECORD").map(PathBuf::from) {
                let name = format!("{}.case", digest(&bytes));
                std::fs::write(folder.join(name), bytes).expect("the case cannot be written");
            }
            exit
        });
    let exit = work.expect("there is no thread").join();
    ExitCode::from(exit.unwrap_or(slag_cli::BROKEN))
}
