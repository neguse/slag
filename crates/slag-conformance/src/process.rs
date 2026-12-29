//! Runs a child process with a time limit, so that a crash or a hang becomes a result.

use std::env::consts::EXE_SUFFIX;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exit {
    Code(i32),
    /// Something other than the program itself ended it, which on Windows is the number of an exception.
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

/// What only the system can do with a child: tell how it ended, and end all that it started.
#[cfg(unix)]
mod system {
    use super::Exit;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{Command, ExitStatus};

    /// Without a group of its own, the children of the child would stay when it is killed.
    pub fn prepare(command: &mut Command) -> &mut Command {
        command.process_group(0)
    }

    pub fn exit(status: ExitStatus) -> Exit {
        let signal = Exit::Signal(status.signal().unwrap_or(0));
        status.code().map_or(signal, Exit::Code)
    }

    pub fn kill_all(child: u32) -> Command {
        let mut kill = Command::new("/bin/kill");
        kill.args(["-KILL", "--", &format!("-{child}")]);
        kill
    }
}

#[cfg(windows)]
mod system {
    use super::Exit;
    use std::process::{Command, ExitStatus};

    pub fn prepare(command: &mut Command) -> &mut Command {
        command
    }

    /// The numbers of the exceptions that end a program are negative, and no program ends with such a number by itself.
    pub fn exit(status: ExitStatus) -> Exit {
        match status.code() {
            Some(code) if code >= 0 => Exit::Code(code),
            code => Exit::Signal(code.unwrap_or(0)),
        }
    }

    pub fn kill_all(child: u32) -> Command {
        let mut kill = Command::new("taskkill");
        kill.args(["/F", "/T", "/PID", &child.to_string()]);
        kill
    }
}

/// Runs `program` in `directory` and kills it with all its children after `limit`.
pub fn run(
    program: &Path,
    args: &[String],
    directory: &Path,
    limit: Duration,
) -> io::Result<Output> {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = system::prepare(&mut command).spawn()?;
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
        kill_all(&mut child);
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
            return Ok(Some(system::exit(status)));
        }
        if start.elapsed() >= limit {
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(1));
    }
}

/// Kills the child and the compilers that it started.
fn kill_all(child: &mut Child) {
    let _ = system::kill_all(child.id())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

/// Returns true if `name` is a program on the search path.
pub fn has_tool(name: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let file = format!("{name}{EXE_SUFFIX}");
    std::env::split_paths(&path).any(|directory| directory.join(&file).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same small programs for the shells of both kinds of systems.
    #[cfg(unix)]
    mod shell {
        pub const PROGRAM: [&str; 2] = ["/bin/sh", "-c"];
        pub const FAILS: &str = "echo out; echo err >&2; exit 3";
        /// Lets a signal end the shell. After one like that of a crash, the system would keep a report for each run of the tests.
        pub const DIES: &str = "kill -KILL $$";
        pub const SIGNAL: i32 = 9;
        pub const HANGS: &str = "echo x; sleep 60 & sleep 60";

        pub fn dies_once(mark: &str) -> String {
            format!("[ -e '{mark}' ] || {{ echo first; touch '{mark}'; {DIES}; }}; echo second")
        }
    }

    #[cfg(windows)]
    mod shell {
        pub const PROGRAM: [&str; 2] = ["cmd", "/C"];
        pub const FAILS: &str = "echo out&echo err>&2&exit 3";
        /// Ends the shell with the number that Windows gives a program that reads where it has no memory.
        pub const DIES: &str = "exit -1073741819";
        pub const SIGNAL: i32 = -1073741819;
        pub const HANGS: &str = "echo x&ping -n 60 127.0.0.1 >nul";

        pub fn dies_once(mark: &str) -> String {
            format!("(if not exist {mark} (echo first&echo x>{mark}&{DIES}))&echo second")
        }
    }

    fn args(script: &str) -> [String; 2] {
        [shell::PROGRAM[1], script].map(str::to_string)
    }

    fn start(script: &str, limit: Duration) -> Output {
        let directory = std::env::temp_dir();
        run(
            Path::new(shell::PROGRAM[0]),
            &args(script),
            &directory,
            limit,
        )
        .unwrap()
    }

    const ENOUGH: Duration = Duration::from_secs(10);

    #[test]
    fn reports_output_and_exit() {
        let output = start(shell::FAILS, ENOUGH);
        assert_eq!(output.exit, Exit::Code(3));
        assert_eq!(output.stdout_text().trim_end(), "out");
        assert_eq!(output.stderr_text().trim_end(), "err");
        assert_eq!(start(shell::DIES, ENOUGH).exit, Exit::Signal(shell::SIGNAL));
    }

    #[test]
    fn a_driver_that_crashes_runs_once_more() {
        let directory = std::env::temp_dir();
        let name = format!("slag-driver-{}", std::process::id());
        let _ = std::fs::remove_file(directory.join(&name));
        let run = |script: &str| {
            let program = Path::new(shell::PROGRAM[0]);
            run_driver(program, &args(script), &directory, ENOUGH).unwrap()
        };
        let output = run(&shell::dies_once(&name));
        assert_eq!(output.exit, Exit::Code(0));
        assert_eq!(output.stdout_text().trim_end(), "second");
        std::fs::remove_file(directory.join(&name)).unwrap();
        assert_eq!(run(shell::DIES).exit, Exit::Signal(shell::SIGNAL));
        // What a runner says itself is a result.
        assert_eq!(run("exit 3").exit, Exit::Code(3));
    }

    #[test]
    fn kills_a_child_that_hangs_with_its_own_children() {
        let start_time = std::time::Instant::now();
        let output = start(shell::HANGS, Duration::from_millis(200));
        assert_eq!(output.exit, Exit::Timeout);
        assert!(start_time.elapsed() < Duration::from_secs(20));
    }
}
