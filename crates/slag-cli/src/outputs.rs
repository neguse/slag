//! Which target and which entry points a file of the command line gets, and options about targets that contradict each other.

use crate::args::{Args, Bad};
use crate::target::{TargetArgs, form_of};
use slag::base::Code;
use slag::ir::Lang;
use slag::{Answer, EntryRequest, Output};

fn wrong<T>(code: u32, what: String) -> Result<T, Bad> {
    Err(Bad::Wrong(code, what))
}

/// The name of a target that the ending of a file stands for.
fn ending(path: &str) -> &str {
    let file = path.rsplit(['/', '\\']).next().unwrap_or("");
    file.rsplit_once('.').map_or("", |(_, ending)| ending)
}

/// Gives every file to a target. Without a `-target` the names of the files say what they are.
///
/// Where a file stands on the command line says nothing, because `slangc` does not look at it either.
pub fn assign(
    targets: &mut Vec<TargetArgs>,
    common: &TargetArgs,
    paths: Vec<String>,
) -> Result<(), Bad> {
    let infers = targets.is_empty();
    let is_alone = targets.len() == 1;
    for path in paths {
        if is_alone {
            targets[0].outputs.push(path);
            continue;
        }
        let name = ending(&path);
        let mut made = common.with_name(name).map_err(|_| {
            let what = match infers {
                true => "add '-target <target>'",
                false => "give it the ending of one of the targets",
            };
            let what = format!("the output path '{path}' does not say what to write; {what}");
            Bad::Wrong(60, what)
        })?;
        match targets.iter_mut().find(|t| t.is_like(&made)) {
            Some(t) => t.outputs.push(path),
            None if infers => {
                made.outputs.push(path);
                targets.push(made);
            }
            None => {
                let what = format!(
                    "the output path '{path}' stands for the target '{0}', but no '-target' asks for it; add '-target {0}' or change the ending",
                    made.name
                );
                return wrong(61, what);
            }
        }
    }
    Ok(())
}

/// Finds files that nothing would be written to, and files that would need more than they can hold.
pub fn check_files(t: &TargetArgs, entries: &[EntryRequest]) -> Result<(), Bad> {
    let (files, wanted) = (t.outputs.len(), entries.len());
    let name = &t.name;
    let both = |what: &str| {
        let (a, b) = (&t.outputs[0], &t.outputs[1]);
        match a == b {
            true => format!("'-o {a}' stands twice for {what}"),
            false => format!("'{a}' and '{b}' both get {what}"),
        }
    };
    match (files, wanted) {
        (0, _) | (1, 0 | 1) => Ok(()),
        (_, 1) => {
            let what = format!("the code of '{}' for the target '{name}'", entries[0].name);
            wrong(80, format!("{}; remove one of them", both(&what)))
        }
        (1, _) if t.has_one_entry_per_file() => {
            wrong(70, too_many(t, &entries[0].name, &entries[1].name))
        }
        _ if files == 1 || files == wanted => Ok(()),
        (_, 0) => {
            let what = both(&format!("the whole code for the target '{name}'"));
            let help = "remove one of them, or name an '-entry' for each";
            wrong(81, format!("{what}; {help}"))
        }
        _ => wrong(
            81,
            format!(
                "the target '{name}' has {files} files for {wanted} entry points; write one '-o' for all of them, or one for each"
            ),
        ),
    }
}

fn too_many(t: &TargetArgs, one: &str, other: &str) -> String {
    format!(
        "'{}' cannot hold '{one}' and '{other}', because a file for the target '{}' has one entry point; write one '-o' behind each '-entry'",
        t.outputs[0], t.name
    )
}

/// Every target with what came out for it.
fn made<'a>(
    args: &'a Args,
    answer: &'a Answer,
) -> impl Iterator<Item = (&'a TargetArgs, &'a Output)> {
    args.targets.iter().zip(&answer.outputs)
}

const NO_ENTRY: &str = "because no function of this program is an entry point; mark one with its stage, such as '[shader(\"compute\")]', or name one with '-entry'";

/// Says why a file cannot hold the program, when only the source says which entry points there are.
pub fn misfit(args: &Args, answer: &Answer) -> Option<String> {
    let mut ones = made(args, answer).filter(|(t, _)| t.has_one_entry_per_file());
    ones.find_map(|(t, o)| {
        let [path] = &t.outputs[..] else {
            return None;
        };
        if o.is_blank {
            return Some(format!("nothing can be written to '{path}', {NO_ENTRY}"));
        }
        if o.code.len() < 2 {
            return None;
        }
        let r = o.reflection.as_ref()?;
        let mut names = r
            .reflection
            .entries
            .iter()
            .map(|(_, e)| r.names.get(e.name));
        Some(too_many(t, names.next()?, names.next()?))
    })
}

/// Files that hold no code. `slangc` writes them without a word, but nobody asks for one on purpose.
pub fn blank(args: &Args, answer: &Answer) -> Vec<String> {
    let blank = made(args, answer).filter(|(_, o)| o.is_blank);
    let paths = blank.flat_map(|(t, _)| &t.outputs);
    paths
        .map(|path| format!("there is no code in '{path}', {NO_ENTRY}"))
        .collect()
}

/// Finds targets that are named twice, and options whose target nobody can tell.
///
/// Options stand behind the target to which they belong.
/// With one target it does not matter, and with none or several `slangc` would lose them.
/// A program that `runs` needs no target, and it computes as exactly as the mode for numbers can ask for.
pub fn check_targets(
    targets: &[TargetArgs],
    common: &TargetArgs,
    runs: bool,
    warnings: &mut Vec<(Code, String)>,
) -> Result<(), Bad> {
    for (i, t) in targets.iter().enumerate() {
        if targets[..i].iter().any(|o| o.is_like(t)) {
            let what = format!(
                "the target '{}' is given twice, and nobody can tell which options belong to it; put them behind one '-target {}'",
                t.name, t.name
            );
            return wrong(50, what);
        }
    }
    if let Some(profile) = common.profiles.last() {
        let what = match targets.len() {
            0 if common.has_other_profiles() || !implies_target(profile) => {
                "no '-target' says to which one it belongs; add it before the '-profile'"
            }
            0 | 1 => "",
            _ => "it stands before several targets; write it behind the '-target' that it is for",
        };
        if !what.is_empty() {
            let code = if targets.is_empty() { 42 } else { 43 };
            return wrong(code, format!("the profile '{profile}' is lost: {what}"));
        }
    }
    if common.is_exact() && targets.len() != 1 {
        return match targets.len() {
            0 if runs => Ok(()),
            0 => wrong(
                44,
                "'-fp-mode precise' changes code, but nothing asks for any; add a '-target'".into(),
            ),
            _ => wrong(
                45,
                "'-fp-mode precise' stands before several targets; write it behind every '-target' that needs it".into(),
            ),
        };
    }
    for t in targets {
        let Some(last) = t.profiles.last() else {
            continue;
        };
        if t.has_other_profiles() {
            let what = format!(
                "the target '{}' gets the profiles '{}'; keep the one that is right",
                t.name,
                t.profiles.join("' and '")
            );
            return wrong(41, what);
        }
        if t.profiles.len() > 1 {
            let what = format!(
                "the target '{}' gets the profile '{last}' twice; remove one of them",
                t.name
            );
            warnings.push((Code::upstream(40), what));
        }
    }
    Ok(())
}

/// Whether `slangc` would choose a target by this profile when no other option does.
fn implies_target(profile: &str) -> bool {
    let of_other = ["spirv", "SPIRV", "metal", "METAL", "wgsl"];
    !of_other
        .iter()
        .any(|o| profile.trim_start_matches('_').starts_with(o))
}

/// Whether a file for this name can only have one entry point. The others can hold a whole program.
pub fn holds_one_entry(name: &str) -> bool {
    match form_of(name) {
        Some((lang, _)) => lang == Lang::Glsl,
        None => name.starts_with("dxbc"),
    }
}
