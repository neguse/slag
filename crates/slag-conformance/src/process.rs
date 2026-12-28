//! Runs a child process with a time limit, so that a crash or a hang becomes a result.

use std::io::{self, Read};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exit {
    Code(i32),
    Signal(i32),
    Timeout,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub exit: Exit,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Output {
    pub fn stdout_text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    pub fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

/// A child that prints more than this is cut off, so that a loop cannot fill the memory.
const OUTPUT_LIMIT: u64 = 64 << 20;

/// Runs `program` in `directory` and kills it with all its children after `limit`.
pub fn run(
    program: &Path,
    args: &[String],
    directory: &Path,
    limit: Duration,
) -> io::Result<Output> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()?;
    let (sender, receiver) = mpsc::channel();
    let stdout = child
        .stdout
        .take()
        .map(Box::new)
        .map(|pipe| pipe as Box<dyn Read + Send>);
    let stderr = child
        .stderr
        .take()
        .map(Box::new)
        .map(|pipe| pipe as Box<dyn Read + Send>);
    for (is_stdout, pipe) in [(true, stdout), (false, stderr)] {
        let Some(mut pipe) = pipe else { continue };
        let sender = sender.clone();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            // A read error leaves what arrived so far, which is all that can be judged.
            let _ = pipe.by_ref().take(OUTPUT_LIMIT).read_to_end(&mut bytes);
            let _ = sender.send((is_stdout, bytes));
        });
    }
    drop(sender);
    let mut output = Output {
        exit: Exit::Timeout,
        stdout: Vec::new(),
        stderr: Vec::new(),
    };
    let start = std::time::Instant::now();
    while let Ok((is_stdout, bytes)) = receiver.recv_timeout(limit.saturating_sub(start.elapsed()))
    {
        match is_stdout {
            true => output.stdout = bytes,
            false => output.stderr = bytes,
        }
    }
    // Both pipes are closed or the time is over, so the child has little left to do.
    if let Some(exit) = wait(&mut child, limit.saturating_sub(start.elapsed()))? {
        output.exit = exit;
    } else {
        kill_group(&mut child);
    }
    Ok(output)
}

/// The same for a program that drives a GPU, which runs once more when it crashes.
///
/// A driver crashes now and then without a reason in the shader, and a shader that is the reason crashes it every time.
/// `tools/check.py` shows what this prints, so that nobody takes a driver for sound that only passes sometimes.
pub fn run_driver(
    program: &Path,
    args: &[String],
    directory: &Path,
    limit: Duration,
) -> io::Result<Output> {
    let first = run(program, args, directory, limit)?;
    let Exit::Signal(signal) = first.exit else {
        return Ok(first);
    };
    let second = run(program, args, directory, limit)?;
    if !matches!(second.exit, Exit::Signal(_)) {
        let command = args.join(" ");
        eprintln!("attention: signal {signal} stopped this, but not when it ran again: {command}");
    }
    Ok(second)
}

fn wait(child: &mut Child, limit: Duration) -> io::Result<Option<Exit>> {
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let signal = Exit::Signal(status.signal().unwrap_or(0));
            return Ok(Some(status.code().map_or(signal, Exit::Code)));
        }
        if start.elapsed() >= limit {
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(1));
    }
}

/// Kills the child and the compilers that it started.
fn kill_group(child: &mut Child) {
    let group = format!("-{}", child.id());
    let _ = Command::new("/bin/kill")
        .args(["-KILL", "--", &group])
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

/// Returns true if `name` is a program on the search path.
pub fn has_tool(name: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|directory| directory.join(name).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str, limit: Duration) -> Output {
        let args = ["-c".to_string(), script.to_string()];
        run(Path::new("/bin/sh"), &args, Path::new("/"), limit).unwrap()
    }

    /// Lets a signal end the shell. After one like that of a crash, the system would keep a report for each run of the tests.
    const DIES: &str = "kill -KILL $$";

    #[test]
    fn reports_output_and_exit() {
        let output = shell("echo out; echo err >&2; exit 3", Duration::from_secs(10));
        assert_eq!(
            (output.exit, output.stdout_text().as_str()),
            (Exit::Code(3), "out\n")
        );
        assert_eq!(output.stderr_text(), "err\n");
        assert_eq!(shell(DIES, Duration::from_secs(10)).exit, Exit::Signal(9));
    }

    #[test]
    fn a_driver_that_crashes_runs_once_more() {
        let mark = std::env::temp_dir().join(format!("slag-driver-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let run = |script: &str| {
            let args = ["-c", script, "sh", mark.to_str().unwrap()].map(str::to_string);
            let limit = Duration::from_secs(10);
            run_driver(Path::new("/bin/sh"), &args, Path::new("/"), limit).unwrap()
        };
        let output = run(&format!(
            "[ -e $1 ] || {{ echo first; touch $1; {DIES}; }}; echo second"
        ));
        assert_eq!(
            (output.exit, output.stdout_text().as_str()),
            (Exit::Code(0), "second\n")
        );
        std::fs::remove_file(&mark).unwrap();
        assert_eq!(run(DIES).exit, Exit::Signal(9));
        // What a runner says itself is a result.
        assert_eq!(run("exit 3").exit, Exit::Code(3));
    }

    #[test]
    fn kills_a_child_that_hangs_with_its_own_children() {
        let start = std::time::Instant::now();
        let output = shell("echo x; sleep 60 & sleep 60", Duration::from_millis(200));
        assert_eq!(output.exit, Exit::Timeout);
        assert!(start.elapsed() < Duration::from_secs(20));
    }
}
