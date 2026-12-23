//! Runs `slagd` for the editor that has started this process.

use slag_lsp::{Host, Server};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

/// How long somebody has to stop writing before the server looks for mistakes.
const PAUSE: Duration = Duration::from_millis(250);

struct Machine;

impl Host for Machine {
    fn read(&mut self, path: &str) -> Option<String> {
        let bytes = std::fs::read(path).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
    fn identity(&mut self, path: &str) -> String {
        let path = std::fs::canonicalize(path);
        path.map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
    fn list(&mut self, folder: &str) -> Vec<(String, bool)> {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let one = |e: std::fs::DirEntry| {
            // A link to a folder would let a search go around in circles.
            let is_folder = e.file_type().is_ok_and(|t| t.is_dir());
            (e.file_name().to_string_lossy().into_owned(), is_folder)
        };
        entries.map(one).collect()
    }
    fn run(&mut self, program: &str, args: &[String], folder: &str, text: &str) -> Option<String> {
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::piped());
        command.stdout(Stdio::piped()).stderr(Stdio::null());
        if std::path::Path::new(folder).is_dir() {
            command.current_dir(folder);
        }
        let mut child = command.spawn().ok()?;
        let mut input = child.stdin.take()?;
        let text = text.to_string();
        // A program that answers before it has read everything would otherwise wait for this one, and this one for it.
        let writer = std::thread::spawn(move || {
            let _ = input.write_all(text.as_bytes());
        });
        let output = child.wait_with_output().ok()?;
        let _ = writer.join();
        let text = String::from_utf8(output.stdout).ok()?;
        output.status.success().then_some(text)
    }
}

/// Reads one message. `None` at the end of the input.
fn receive(input: &mut impl BufRead) -> Option<String> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<u64>().ok();
        }
    }
    let mut body = Vec::new();
    // The length is only a claim, so no memory is taken for it in advance.
    let read = input.take(length?).read_to_end(&mut body).ok()?;
    (read as u64 == length?).then(|| String::from_utf8_lossy(&body).into_owned())
}

fn send(messages: Vec<String>) {
    let mut out = std::io::stdout().lock();
    for m in messages {
        // An editor that has gone away also closes the input, which ends the server.
        let _ = write!(out, "Content-Length: {}\r\n\r\n{m}", m.len());
    }
    let _ = out.flush();
}

fn serve(messages: &Receiver<String>) -> u8 {
    let mut server = Server::new();
    loop {
        // Everything that has arrived is taken first, because it can withdraw a question.
        while let Ok(m) = messages.try_recv() {
            server.push(&m);
        }
        if server.has_work() {
            send(server.work(&mut Machine));
        } else {
            let next = match server.is_behind() {
                true => messages.recv_timeout(PAUSE),
                false => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(m) => server.push(&m),
                Err(RecvTimeoutError::Timeout) => send(server.idle(&mut Machine)),
                // The editor is gone without a word.
                Err(RecvTimeoutError::Disconnected) => return 1,
            }
        }
        if let Some(code) = server.exit() {
            return code;
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-v" || a == "--version") {
        println!("slagd {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let (sender, messages) = mpsc::channel();
    std::thread::spawn(move || {
        let mut input = BufReader::new(std::io::stdin());
        while let Some(m) = receive(&mut input) {
            if sender.send(m).is_err() {
                break;
            }
        }
    });
    // The compiler needs more stack than the main thread of some systems has.
    let work = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || serve(&messages));
    let code = work.map(|t| t.join().unwrap_or(101));
    ExitCode::from(code.unwrap_or(101))
}
