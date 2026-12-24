//! Options that are meant for the compilers and tools that `slangc` calls.
//!
//! slag calls none of them, so what they are told has no meaning here.
//! Build scripts pass such options even for targets where the tool has nothing to do, so their form is checked and their content is left out.

use crate::args::Bad;
use slag::ir::Lang;

/// The tools that `slangc` can call, and its names for whatever compiles or links.
const TOOLS: [&str; 15] = [
    "fxc",
    "dxc",
    "glslang",
    "spirv-dis",
    "clang",
    "visualstudio",
    "gcc",
    "genericcpp",
    "nvrtc",
    "llvm",
    "spirv-opt",
    "metal",
    "tint",
    "downstream",
    "linker",
];
/// The last names of [`TOOLS`] stand for whatever compiler or linker is used, and are none on their own.
const GENERAL: usize = 2;

/// Whether this is a compiler or tool that has a path of its own.
pub fn is_compiler(name: &str) -> bool {
    TOOLS[..TOOLS.len() - GENERAL].contains(&name)
}

/// Ends the options after `-X<tool>...`.
const END: &str = "-X.";

fn wrong<T>(code: u32, what: String) -> Result<T, Bad> {
    Err(Bad::Wrong(code, what))
}

/// Says that options for a tool are lost, if that tool would have made the code for a target.
pub fn missed(tool: &str, target: Option<Lang>) -> Option<String> {
    let (name, language) = match (tool, target?) {
        ("dxc" | "downstream", Lang::Dxil) => ("dxc", "DXIL"),
        ("spirv-opt" | "downstream", Lang::Spirv) => ("spirv-opt", "SPIR-V"),
        _ => return None,
    };
    Some(format!(
        "the options behind '-X{tool}' change nothing, because slag writes {language} without '{name}'; run '{name}' yourself if they matter"
    ))
}

/// Gives the command line without `-X<tool> <option>` and without `-X<tool>... <options> -X.`, and the tools that were named.
///
/// These go first, because the option for a tool can look like an option for slag, or like a file.
pub fn left_out(args: &[String]) -> Result<(Vec<String>, Vec<String>), Bad> {
    let (mut out, mut tools) = (Vec::new(), Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let Some(rest) = a.strip_prefix("-X") else {
            out.push(a.clone());
            continue;
        };
        if a == END {
            let what = format!("'{END}' ends options for a tool, but none are open; remove it");
            return wrong(100003, what);
        }
        let group = rest.strip_suffix("...");
        let tool = group.unwrap_or(rest);
        if tool.is_empty() {
            let what = format!("'{a}' does not name a tool; write '-Xdxc' for DXC, for example");
            return wrong(100004, what);
        }
        if !TOOLS.contains(&tool) {
            let names = TOOLS.join("', '");
            let what = format!("there is no tool '{tool}' for '{a}'; the tools are '{names}'");
            return wrong(100000, what);
        }
        tools.push(tool.to_string());
        if group.is_none() {
            if it.next().is_none() {
                return wrong(100001, format!("'{a}' needs a value"));
            }
            continue;
        }
        // The end of the outermost group can be missing, and then it takes the rest of the line.
        let mut open = 1;
        while open > 0 {
            match it.next() {
                Some(a) if a == END => open -= 1,
                Some(a) if a.starts_with("-X") && a.ends_with("...") => open += 1,
                Some(_) => {}
                None if open == 1 => break,
                None => {
                    let what = format!(
                        "'{a}' has options for another tool inside that do not end; write '{END}' behind them"
                    );
                    return wrong(100002, what);
                }
            }
        }
    }
    Ok((out, tools))
}
