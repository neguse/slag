//! Runs `slagc` with the files and the output of this process.

use slag_cli::{BROKEN, System};
use std::fs::File;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

struct Process;

impl System for Process {
    fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }
    fn identity(&mut self, path: &str) -> String {
        let path = std::fs::canonicalize(path);
        let path = path
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Windows puts a mark before such a path, and the build tools that read a list of files do not know it.
        match path.strip_prefix(r"\\?\UNC\") {
            Some(share) => format!(r"\\{share}"),
            None => path.strip_prefix(r"\\?\").unwrap_or(&path).to_string(),
        }
    }
    fn write(&mut self, path: &str, bytes: &[u8]) -> bool {
        std::fs::write(path, bytes).is_ok()
    }
    // Nobody can be told when the reader of the output has gone away.
    fn print(&mut self, bytes: &[u8]) {
        let _ = std::io::stdout().write_all(bytes);
    }
    fn print_error(&mut self, text: &str) {
        let _ = std::io::stderr().write_all(text.as_bytes());
    }
    fn read_input(&mut self) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        let read = std::io::stdin().read_to_end(&mut bytes);
        read.is_ok().then_some(bytes)
    }
    fn has_terminal(&self) -> bool {
        std::io::stderr().is_terminal()
    }
    fn find_program(&mut self, name: &str) -> Option<String> {
        let folders: Vec<PathBuf> = match Path::new(name).components().count() {
            1 => std::env::split_paths(&std::env::var_os("PATH")?).collect(),
            _ => vec![PathBuf::new()],
        };
        let files = folders.into_iter().flat_map(|f| {
            let plain = f.join(name);
            let with_ending = plain.with_extension(std::env::consts::EXE_EXTENSION);
            [plain, with_ending]
        });
        let found = files.into_iter().find(|f| f.is_file())?;
        Some(found.to_string_lossy().into_owned())
    }
    fn show_to(
        &mut self,
        program: &str,
        args: &[String],
        ending: &str,
        content: &[u8],
    ) -> Option<(bool, String)> {
        // The folder can belong to everybody, so what is already there may be a link to a file of somebody else.
        let (file, mut open) = (0..100).find_map(|n| {
            let name = format!("slagc-{}-{n}.{ending}", std::process::id());
            let path = std::env::temp_dir().join(name);
            Some((path.clone(), File::create_new(path).ok()?))
        })?;
        let is_written = open.write_all(content).is_ok();
        drop(open);
        let done = Command::new(program).args(args).arg(&file).output();
        let _ = std::fs::remove_file(&file);
        let done = done.ok().filter(|_| is_written)?;
        let said = [done.stdout, done.stderr].concat();
        Some((
            done.status.success(),
            String::from_utf8_lossy(&said).into_owned(),
        ))
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The compiler needs more stack than the main thread of some systems has.
    let work = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || slag_cli::run(&args, &mut Process));
    let code = work.map(|t| t.join().unwrap_or(BROKEN));
    ExitCode::from(code.unwrap_or(BROKEN))
}
