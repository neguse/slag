//! Puts cases together, and runs them on this machine.
//!
//!     slag-device pack FOLDER BUNDLE      makes a bundle of the cases that slagc-record wrote
//!     slag-device join BUNDLE FROM...     makes one bundle of several
//!     slag-device run BUNDLE [STACK]      runs all cases, each with this many KiB of stack
//!     slag-device show BUNDLE INDEX       prints what one case prints here

use slag_device::{Bundle, largest, start_measuring};
use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

/// What secondary threads have on iOS. The library has to work with it.
const STACK: usize = 512;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["pack", folder, to] => pack(folder, to),
        ["join", to, ref from @ ..] => join(from.iter().map(|f| f.to_string()), to),
        ["run", bundle] => run(bundle, STACK),
        ["run", bundle, stack] => run(bundle, stack.parse().unwrap_or(STACK)),
        ["show", bundle, index] => show(bundle, index.parse().unwrap_or(0)),
        _ => Err(
            "usage: slag-device pack FOLDER BUNDLE | join BUNDLE FROM... | run BUNDLE [STACK] | show BUNDLE INDEX".into(),
        ),
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(what) => {
            eprintln!("{what}");
            ExitCode::from(2)
        }
    }
}

type Done = Result<bool, String>;

fn open(path: &str) -> Result<Bundle, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Bundle::read(&bytes).ok_or(format!("{path} is not a bundle"))
}

fn pack(folder: &str, to: &str) -> Done {
    let files = std::fs::read_dir(folder).map_err(|e| format!("{folder}: {e}"))?;
    let files = files.flatten().map(|f| f.path());
    join(files.map(|f| f.to_string_lossy().into_owned()), to)
}

fn join(from: impl Iterator<Item = String>, to: &str) -> Done {
    let mut bundle = Bundle::default();
    for f in from {
        bundle.append(open(&f)?);
    }
    bundle.tidy();
    let bytes = bundle.write();
    let (cases, files) = (bundle.cases.len(), bundle.contents.len());
    println!(
        "{cases} cases with {files} files, {} KB",
        bytes.len() / 1024
    );
    std::fs::write(to, bytes).map_err(|e| format!("{to}: {e}"))?;
    Ok(true)
}

fn show(path: &str, index: usize) -> Done {
    let bundle = open(path)?;
    if index >= bundle.cases.len() {
        return Err(format!("there are only {} cases", bundle.cases.len()));
    }
    let (out, error) = bundle.show(index);
    println!("{}", bundle.cases[index].args.join(" "));
    let _ = std::io::stdout().write_all(&out);
    eprint!("{error}");
    Ok(true)
}

fn run(path: &str, stack: usize) -> Done {
    let bundle = Arc::new(open(path)?);
    let mut different = 0;
    let mut times = Vec::new();
    let mut heaps = Vec::new();
    for i in 0..bundle.cases.len() {
        let before = start_measuring();
        let start = Instant::now();
        let b = bundle.clone();
        let work = std::thread::Builder::new()
            .stack_size(stack << 10)
            .spawn(move || b.differences(i));
        let found = work.map_err(|e| e.to_string())?.join();
        times.push((start.elapsed(), i));
        heaps.push((largest() - before, i));
        let found = found.unwrap_or_else(|_| vec!["slag has panicked".into()]);
        if !found.is_empty() {
            different += 1;
            println!(
                "{i}: {}: {}",
                found.join(", "),
                bundle.cases[i].args.join(" ")
            );
        }
    }
    let count = times.len();
    println!("{count} cases, {different} different");
    times.sort_unstable();
    heaps.sort_unstable();
    let name = |i: usize| bundle.cases[i].args.join(" ");
    if let (Some(&(t, i)), Some(&(h, k))) = (times.last(), heaps.last()) {
        let ms = |t: std::time::Duration| t.as_secs_f64() * 1e3;
        let mb = |h: usize| h as f64 / 1e6;
        let (half, most) = (count / 2, count * 95 / 100);
        let total: f64 = times.iter().map(|t| ms(t.0)).sum();
        println!(
            "time: {total:.0} ms in total, median {:.2}, 95% {:.2}, longest {:.0} in {i}: {}",
            ms(times[half].0),
            ms(times[most].0),
            ms(t),
            name(i)
        );
        println!(
            "heap: median {:.1} MB, 95% {:.1}, largest {:.1} in {k}: {}",
            mb(heaps[half].0),
            mb(heaps[most].0),
            mb(h),
            name(k)
        );
    }
    Ok(different == 0)
}
