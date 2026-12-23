//! Copies of the pinned sources, and answers of the upstream binary that later runs reuse.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::directive::{self, Directive, Kind};
use crate::process::{Exit, Output};

/// FNV-1a, which is enough to notice a change and gives the same value on every machine.
pub fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3)
    })
}

/// The short form that the ledger shows.
pub fn content_hash(bytes: &[u8]) -> String {
    format!("{:012x}", digest(bytes) >> 16)
}

/// Unpacks `folders` of `revision` into `target`, unless an earlier run did.
///
/// Tests write files next to their sources, so they never run inside the repository itself.
pub fn unpack(
    repository: &Path,
    revision: &str,
    folders: &[&str],
    target: &Path,
) -> Result<(), String> {
    if target.exists() {
        return Ok(());
    }
    let fail = |error: io::Error| format!("cannot unpack {}: {error}", repository.display());
    let partial = target.with_extension("partial");
    if partial.exists() {
        fs::remove_dir_all(&partial).map_err(fail)?;
    }
    fs::create_dir_all(&partial).map_err(fail)?;
    let mut archive = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(["archive", "--format=tar", revision])
        .args(folders)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(fail)?;
    let pipe = archive.stdout.take().ok_or("`git archive` has no output")?;
    let unpacked = Command::new("tar")
        .arg("-xf")
        .arg("-")
        .current_dir(&partial)
        .stdin(pipe)
        .status();
    let archived = archive.wait().map_err(fail)?;
    if !unpacked.map_err(fail)?.success() || !archived.success() {
        let place = repository.display();
        return Err(format!("cannot unpack the revision {revision} of {place}"));
    }
    fs::rename(&partial, target).map_err(fail)
}

/// One test line of the pinned revision, or one example of the specification.
#[derive(Clone, Debug)]
pub struct Test {
    /// The path from the root of the repository.
    pub path: String,
    pub directive: Directive,
    pub kind: Kind,
    /// The hash of the test file.
    pub hash: String,
}

/// Lists the test lines of an unpacked revision, sorted by path and index.
pub fn tests(root: &Path) -> Result<Vec<Test>, String> {
    let mut files = Vec::new();
    for folder in ["tests", "docs/generated/tests"] {
        walk(root, folder, &mut files).map_err(|error| format!("{folder}: {error}"))?;
    }
    files.sort();
    let mut tests = Vec::new();
    for path in files {
        let bytes = fs::read(root.join(&path)).map_err(|error| format!("{path}: {error}"))?;
        let text = String::from_utf8_lossy(&bytes);
        let hash = content_hash(&bytes);
        for directive in
            directive::parse(&path, &text).map_err(|error| format!("{path}: {error}"))?
        {
            tests.push(Test {
                kind: directive.kind(golden(root, &path, directive.index, ".expected").is_some()),
                path: path.clone(),
                directive,
                hash: hash.clone(),
            });
        }
    }
    Ok(tests)
}

fn walk(root: &Path, folder: &str, files: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(root.join(folder))? {
        let entry = entry?;
        let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            walk(root, &path, files)?;
        } else if directive::is_test_file(&path) {
            files.push(path);
        }
    }
    Ok(())
}

/// Reads the golden file of a test line, which upstream names after the index or after the file alone.
pub fn golden(root: &Path, path: &str, index: usize, ending: &str) -> Option<String> {
    let numbered = format!("{path}.{index}{ending}");
    let plain = format!("{path}{ending}");
    let names = if index == 0 {
        vec![plain]
    } else {
        vec![numbered, plain]
    };
    names
        .iter()
        .find_map(|name| fs::read(root.join(name)).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Stored answers, one file for each command.
pub struct Cache {
    pub directory: PathBuf,
}

impl Cache {
    fn file(&self, key: &str) -> PathBuf {
        let name = format!("{:016x}", digest(key.as_bytes()));
        self.directory.join(&name[..2]).join(&name[2..])
    }

    /// The first line of an entry is its exit, and the second one gives the length of the standard output.
    pub fn load(&self, key: &str) -> Option<Output> {
        let bytes = fs::read(self.file(key)).ok()?;
        let mut parts = bytes.splitn(3, |&byte| byte == b'\n');
        let mut header = || std::str::from_utf8(parts.next()?).ok()?.parse::<i32>().ok();
        let (code, length) = (header()?, header()? as usize);
        let body = parts.next()?;
        Some(Output {
            exit: Exit::Code(code),
            stdout: body.get(..length)?.to_vec(),
            stderr: body.get(length..)?.to_vec(),
        })
    }

    /// Stores a normal exit only, because a crash or a timeout may depend on the load of the machine.
    pub fn store(&self, key: &str, output: &Output) -> io::Result<()> {
        let Exit::Code(code) = output.exit else {
            return Ok(());
        };
        let file = self.file(key);
        let folder = file.parent().unwrap_or(&self.directory);
        fs::create_dir_all(folder)?;
        let mut bytes = format!("{code}\n{}\n", output.stdout.len()).into_bytes();
        bytes.extend_from_slice(&output.stdout);
        bytes.extend_from_slice(&output.stderr);
        // Another thread may read the entry while this one writes it.
        let partial = file.with_extension(format!("{:?}", std::thread::current().id()));
        fs::write(&partial, bytes)?;
        fs::rename(&partial, &file)
    }
}

/// A fenced code block of the specification.
#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    /// Counts the blocks of a file from 1.
    pub index: usize,
    /// The 1-based line of the opening fence.
    pub line: usize,
    pub code: String,
}

/// Finds the fenced blocks of a chapter. A block may be inside a quotation.
pub fn examples(text: &str) -> Vec<Example> {
    let mut found: Vec<Example> = Vec::new();
    let mut open: Option<Example> = None;
    for (number, line) in (1..).zip(text.lines()) {
        let content = match line.strip_prefix('>') {
            Some(quoted) => quoted.strip_prefix(' ').unwrap_or(quoted),
            None => line,
        };
        let is_fence = ["```", "~~~"]
            .iter()
            .any(|fence| content.trim_start().starts_with(fence));
        match &mut open {
            None if is_fence => {
                open = Some(Example {
                    index: found.len() + 1,
                    line: number,
                    code: String::new(),
                });
            }
            None => {}
            Some(_) if is_fence => found.extend(open.take()),
            Some(example) => {
                example.code += content;
                example.code += "\n";
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_fenced_examples() {
        let text = "a\n```hlsl\nint x;\n```\n> note\n> ~~~\n> f();\n>\n> ~~~\n```\nopen";
        let found = examples(text);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].line, found[0].code.as_str()), (2, "int x;\n"));
        assert_eq!((found[1].index, found[1].code.as_str()), (2, "f();\n\n"));
    }

    #[test]
    fn stores_answers() {
        let directory = std::env::temp_dir().join(format!("slag-cache-{}", std::process::id()));
        let cache = Cache { directory };
        let output = Output {
            exit: Exit::Code(-1),
            stdout: b"a\nb".to_vec(),
            stderr: b"\xff\n".to_vec(),
        };
        assert_eq!(cache.load("key"), None);
        cache.store("key", &output).unwrap();
        assert_eq!(cache.load("key"), Some(output.clone()));
        let hang = Output {
            exit: Exit::Timeout,
            ..output
        };
        cache.store("hang", &hang).unwrap();
        assert_eq!(cache.load("hang"), None);
        fs::remove_dir_all(&cache.directory).unwrap();
    }
}
