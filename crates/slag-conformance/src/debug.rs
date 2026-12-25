//! Judges the lines that follow a program with a debugger.
//!
//! The file is compiled to SPIR-V with debug information, and its comments tell the debugger what to do.
//! `tools/upstream/debugger.py` builds the program for that from upstream's own debugger.

use std::fs;
use std::path::Path;

use crate::judge;
use crate::ledger::{State, Verdict};
use crate::process::{self, Exit};
use crate::runner::{Lab, Outcome, rules};
use crate::subject::{Run, compile_args};
use crate::work::Test;

const METHOD: &str = "text";
const COMMAND: &str = "// SPVDB-CMD:";

/// Finds the commands for the debugger, which stand in lines of their own.
fn commands(source: &str) -> String {
    let lines = source.lines();
    let commands = lines.filter_map(|line| line.trim_start().strip_prefix(COMMAND));
    commands.fold(String::new(), |all, command| {
        all + command.trim_start() + "\n"
    })
}

impl Lab {
    pub fn debug(&self, test: &Test, source: &str) -> Result<Outcome, String> {
        let Some(debugger) = &self.spirv_debug else {
            return Ok(Outcome {
                verdict: Verdict::Skipped("tool-spvdb".into()),
                ..Outcome::new(METHOD, State::Undecided, None)
            });
        };
        let file = |ending: &str| {
            let name = format!("{}-{}.{ending}", test.path, test.directive.index);
            self.scratch_file(&name)
        };
        let files = [file("spv"), file("debug.txt")];
        let mut args = compile_args(test);
        args.extend(["-target", "spirv", "-g2", "-o", &files[0]].map(str::to_string));
        let compiled = self.subject.slangc(args)?;
        if compiled.output.exit != Exit::Code(0) {
            let judgement = Err("the file does not compile".into());
            return Ok(self.decide(METHOD, &compiled, judgement));
        }
        fs::write(&files[1], commands(source)).map_err(|error| error.to_string())?;
        let output = process::run(debugger, &files, &self.scratch, self.subject.limit)
            .map_err(|error| format!("{}: {error}", debugger.display()))?;
        let prefix = test.directive.option("filecheck").unwrap_or_default();
        let text = output.stdout_text();
        let judgement = match output.exit {
            Exit::Code(0) => self.file_check(test, source, prefix, &text),
            _ => Err(judge::harness_text(&output)),
        };
        let command = format!("{} {}", Path::new(debugger).display(), files.join(" "));
        let run = Run { command, output };
        let mut outcome = self.decide(METHOD, &run, judgement);
        outcome.commands.insert(0, compiled.command);
        Ok(Outcome {
            expected: rules(source, prefix),
            actual: text,
            ..outcome
        })
    }
}

#[cfg(test)]
mod tests {
    use super::commands;

    #[test]
    fn commands_stand_in_lines_of_their_own() {
        let source = "// SPVDB-CMD: run\n  // SPVDB-CMD:  read 0 2\nint a; // SPVDB-CMD: step\n";
        assert_eq!(commands(source), "run\nread 0 2\n");
    }
}
