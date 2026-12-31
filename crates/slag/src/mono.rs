//! The program between the front half and the back half of the compiler, as a text.
//!
//! The back half can then work on a real program without its sources.
//! The first line says for which target the front half has made the program, because it can look different for another one.
//! The front half has also said by then what this target refuses, and nothing in the text would say it again.

use crate::message::messages;
use crate::output::{self, Writing};
use crate::{Answer, CodeTarget, EntryRequest, Output, Reflected, Request, Status, Target};
use slag_base::{
    Code, Diag, Diags, Holder, List, Loc, Meter, Name, Names, Set, Severity, Shared, SourceId,
    Sources, Span, Text, text,
};
use slag_ir::spirv::{self, Block};
use slag_ir::{
    Const, Divided, EntryParam, Global, GlobalKind, Mode, Module, Mono, Offer, Op, Room, Rule,
    Scalar, Space, Type,
};

/// The text is no program.
const UNREADABLE: Code = Code::own(400);
/// The program breaks a rule of the IR.
const BROKEN: Code = Code::own(401);
/// The program was made for another target.
const ELSEWHERE: Code = Code::own(402);
/// The request names other entry points than the program has.
const OTHER_ENTRIES: Code = Code::own(403);
/// Something in a block of SPIR-V does not fit.
/// The front half says so with the same number.
const MISFIT: Code = Code::own(202);

/// What the first line begins with.
const MADE_FOR: &str = "expanded for ";

/// Everything about a target that the front half can see.
///
/// Nobody reads this back. Two targets are the same when they are written in the same way.
fn described(offer: &Offer) -> Text {
    let p = &offer.platform;
    let mut out = Text::from(p.lang.name());
    if p.version != (0, 0) {
        out.push_str(&text!(" {}.{}", p.version.0, p.version.1));
    }
    let rules = [
        ("constants", p.constant_rules),
        ("storage", p.storage_rules),
    ];
    for (what, rules) in rules {
        if let Some(rules) = rules {
            out.push_str(&text!(" {what} {}", rules.name()));
        }
    }
    out.push_str(match offer.rule {
        Rule::Any => " with any of ",
        Rule::Open => " with ",
        Rule::Limit => " with only ",
    });
    out.push_str(&text!("{:?}", offer.has));
    if let Some(other) = &offer.stands_for {
        out.push_str(&text!(" as {other:?}"));
    }
    out
}

pub(crate) fn print(module: &Module<Mono>, names: &Names, offer: &Offer) -> Text {
    let program = slag_ir::print_all(module, names);
    text!("{MADE_FOR}{}\n{program}", described(offer))
}

/// The back half: writes a program that has no mistakes any more.
pub(crate) fn finish(
    module: &Module<Mono>,
    all_names: &Names,
    sources: &Sources,
    (request, target): (&Request, &CodeTarget),
    meter: &mut Meter,
    found: &mut Diags,
) -> Output {
    let left = meter.left();
    let write = |shows_variables, names: &mut Names, found: &mut Diags| {
        let how = Writing {
            request,
            target,
            sources,
            shows_variables,
        };
        let mut room = Room::new(left);
        let written = output::write(module, how, &mut room, names, found);
        (written, room.is_over())
    };
    let shows_variables = target.shows_variables();
    let before = found.len();
    let mut names = all_names.clone();
    let (mut written, mut is_over) = write(shows_variables, &mut names, found);
    if written.is_none() && shows_variables {
        // What a debugger would show is no reason to refuse a program.
        meter.work(module.insts());
        names = all_names.clone();
        found.truncate(before);
        (written, is_over) = write(false, &mut names, found);
    }
    if is_over {
        meter.overflow();
    }
    // A program that the back half cannot write is the one that somebody wants to look at.
    let mono = target
        .tells_mono
        .then(|| print(module, all_names, &target.offer(request)));
    match written {
        None => Output {
            mono,
            ..Output::empty(Status::Failed)
        },
        Some(written) => Output {
            code: written.code,
            is_blank: written.is_blank,
            descriptions: written.descriptions,
            fours: written.fours,
            reflection: Some(Reflected {
                reflection: written.reflection,
                names: Shared::new(names),
            }),
            mono,
            ..Output::empty(Status::Ok)
        },
    }
}

/// Makes the code for all targets of a request from a text that [`Output::mono`] has given, as [`Session::compile`](crate::Session::compile) does from sources.
///
/// What the request says about sources changes nothing, because all of that has happened before the text was written.
/// When it names entry points, they have to be those of the program.
/// The text does not tell where the code was in its sources, so the output has no lines of them either.
/// `path` is the name of the text in messages.
pub fn compile_mono(path: &str, text: &str, request: &Request) -> Answer {
    let mut sources = Sources::default();
    let file = sources.add_file(path, Text::from(text));
    let mut meter = Meter::unlimited();
    meter.begin_request(request.limits.work_per_request);
    meter.allow(request.limits.bytes_per_session);
    let (mut outputs, mut all) = (List::new(), Diags::new());
    let count = request.targets.iter().filter(|t| **t != Target::None);
    let count = count.count();
    if let Some((module, names, made_for)) = read(&sources, file, request, &mut all) {
        // No session holds anything besides, because nothing of the front half is there.
        meter.hold(&[
            (Holder::Sources, sources.bytes() + names.bytes()),
            (Holder::Program, module.bytes()),
        ]);
        for target in &request.targets {
            let mut found = Diags::new();
            let output = match target {
                Target::None => Output::empty(Status::Ok),
                Target::Preprocessed | Target::Interpreter(_) => {
                    let help = "compile the text for the target in its first line";
                    let what = "to do anything with such a text but to write code";
                    found.push(Diag::unsupported(made_for, what, help));
                    Output::empty(Status::Failed)
                }
                Target::Code(t) => {
                    let wanted = described(&t.offer(request));
                    match sources.text(made_for).strip_prefix(MADE_FOR) == Some(&*wanted) {
                        true => {
                            meter.work(module.insts());
                            let how = (request, t);
                            finish(&module, &names, &sources, how, &mut meter, &mut found)
                        }
                        false => {
                            found.push(for_another_target(made_for, &wanted));
                            Output::empty(Status::Failed)
                        }
                    }
                }
            };
            all.add_for_target(found, outputs.len() as u32, count);
            outputs.push(output);
        }
    }
    let shown = request.warnings.apply(all);
    let is_wrong = shown.has_errors() || outputs.iter().any(|o| o.status != Status::Ok);
    let status = match (meter.check().is_err(), is_wrong) {
        (true, _) => Status::Limit,
        (_, true) => Status::Failed,
        _ => Status::Ok,
    };
    outputs.resize(request.targets.len(), Output::empty(status));
    Answer {
        status,
        missing: List::new(),
        files: List::from([Text::from(path)]),
        reads: List::from([(Text::from(path), 0)]),
        messages: messages(&shown, &sources, &request.targets),
        outputs,
    }
}

fn with_other_entries(
    request: &Request,
    module: &Module<Mono>,
    names: &Names,
    made_for: Span,
) -> Option<Diag> {
    let entries = module.entries.iter().map(|(_, e)| e);
    let mut pairs = request.entries.iter().zip(entries);
    let is_same = |(wanted, e): (&EntryRequest, &slag_ir::EntryPoint)| {
        // Its arguments have gone into the function.
        let name = wanted.name.split('<').next().unwrap_or_default().trim();
        name == names.get(e.name) && wanted.stage.is_none_or(|s| s == e.stage)
    };
    let count = request.entries.len();
    if count == 0 || count == module.entries.len() && pairs.all(is_same) {
        return None;
    }
    let all = module
        .entries
        .iter()
        .map(|(_, e)| text!("'{}' for the stage '{}'", names.get(e.name), e.stage.name()));
    let all: List<Text> = all.collect();
    let all = match all.is_empty() {
        true => Text::from("no entry point"),
        false => Text::joined(all.iter().map(|t| &**t), " and "),
    };
    let what = "the request names other entry points than this program has";
    let d = Diag::new(Severity::Error, OTHER_ENTRIES, made_for, what)
        .note(Span::NONE, text!("the program has {all}"))
        .help("name all of them in the same order, or none");
    Some(d)
}

fn for_another_target(made_for: Span, wanted: &str) -> Diag {
    let what = "this program was made for another target";
    Diag::new(Severity::Error, ELSEWHERE, made_for, what)
        .note(Span::NONE, text!("the command asks for {wanted}"))
        .help("ask for the target, the profile, the capabilities and the layout rules in this line, or make the text again from the sources")
}

/// The program, its names, and the line that says for which target it is. `None` when the diagnostics say what is wrong.
fn read(
    sources: &Sources,
    file: SourceId,
    request: &Request,
    diags: &mut Diags,
) -> Option<(Module<Mono>, Names, Span)> {
    let start = sources.start_of(file);
    let whole = &sources.get(file).text;
    let first = whole.split('\n').next().unwrap_or_default();
    let made_for = Span::at(start, first.trim_end().len());
    let mut wrong = |code, at, what: Text, help: &str| {
        diags.push(Diag::new(Severity::Error, code, at, what).help(help));
    };
    if !first.starts_with(MADE_FOR) {
        let what = text!("the first line does not say for which target the program is");
        let help =
            text!("write a program with '-mono-ir'; its first line starts with '{MADE_FOR}'");
        wrong(UNREADABLE, made_for, what, &help);
        return None;
    }
    let mut names = Names::new();
    let rest = whole.get(first.len() + 1..).unwrap_or_default();
    let module: Module<Mono> = match slag_ir::parse(rest, &mut names) {
        Ok(module) => module,
        Err(e) => {
            let at = line(start, whole, e.line as usize);
            let help = "write the text again with '-mono-ir', or change this line";
            wrong(UNREADABLE, at, e.what, help);
            return None;
        }
    };
    let mut problems = slag_ir::verify(&module, &names);
    problems.append(&mut only_before_the_back_half(&module, &names));
    if let Some(problem) = problems.first() {
        let what = text!("this program breaks a rule of the IR: {problem}");
        let help = "write the text again with '-mono-ir', or change what the message names";
        wrong(BROKEN, made_for, what, help);
        return None;
    }
    if let Some(set) = unknown_set(&module, &names) {
        let what = text!("there is no set of extended instructions '{set}'");
        let help =
            "write a known one, such as \"GLSL.std.450\", or one that starts with \"NonSemantic.\"";
        diags.push(Diag::new(Severity::Error, MISFIT, made_for, what).help(help));
        return None;
    }
    if let Some(d) = with_other_entries(request, &module, &names, made_for) {
        diags.push(d);
        return None;
    }
    Some((module, names, made_for))
}

/// What the back half expects of a program, and what is not true any more while it works on one.
fn only_before_the_back_half(m: &Module<Mono>, names: &Names) -> List<Text> {
    let mut problems = List::new();
    if m.roots().is_empty() && !m.funcs.is_empty() {
        problems.push("there are functions, but no 'entry' starts one".into());
    }
    // Every other address is that of something in the program, and the passes look for it.
    let is_lost = |t| matches!(m.ty(t), Type::Ptr { space, .. } if !space.is_device() && space != Space::Shared);
    for (_, g) in m.globals.iter() {
        let name = names.get(g.name);
        if !is_where_it_belongs(m, g) {
            problems.push(text!("global {name}: it cannot be in this memory"));
        }
        if is_lost(g.ty) || m.ty(g.ty) == Type::Void {
            problems.push(text!(
                "global {name}: it holds nothing that a program can keep"
            ));
        }
    }
    for (_, s) in m.structs.iter() {
        // A field without bytes lies where the next one does, and then only the names tell the passes which one an address leads to.
        let mut seen = Set::new();
        if let Some(f) = s.fields.iter().find(|f| !seen.insert(f.name)) {
            let (name, field) = (names.get(s.name), names.get(f.name));
            problems.push(text!("struct {name}: two fields have the name '{field}'"));
        }
    }
    for &c in slag_ir::used_constants(m).iter() {
        if let &Const::Zero(t) | &Const::Undef(t) = m.consts.get(c)
            && is_lost(t)
        {
            problems.push("a constant is an address, but not one that a program can keep".into());
        }
    }
    for (_, f) in m.funcs.iter() {
        for (p, v) in f.params.iter().zip(f.body.params().iter()) {
            let is_local = matches!(
                m.ty(f.body.values[v]),
                Type::Ptr {
                    space: Space::Local,
                    ..
                }
            );
            if matches!(p.mode, Mode::Out | Mode::InOut) && !is_local {
                let name = names.get(f.name);
                problems.push(text!(
                    "function {name}: a parameter that is given back is not in a variable of the caller"
                ));
            }
        }
        for &i in f.body.order.as_slice() {
            let i = &f.body.insts[i];
            let is_bool = |v| m.ty(f.body.values[v]) == Type::Scalar(Scalar::Bool);
            let what = match i.op {
                Op::Shown | Op::Tell => "says what a debugger shows",
                Op::EmitVertex | Op::EndStrip if i.args.is_empty() => "names no stream",
                // SPIR-V has it as a `bool`, and every other target as a number.
                Op::TexSample | Op::TexGather | Op::TexLoad
                    if i.results.iter().nth(1).is_some_and(is_bool) =>
                {
                    "gives its status as a 'bool'"
                }
                _ => continue,
            };
            let (name, op) = (names.get(f.name), i.op.name());
            problems.push(text!(
                "function {name}: '{op}' {what}, which the front half never writes"
            ));
        }
    }
    for (_, e) in m.entries.iter() {
        // In a stage whose groups no pass divides, it would stay until the check behind the passes, which takes it for a mistake of slag.
        if e.setup.fours == Divided::ByModel {
            let name = names.get(e.name);
            problems.push(text!(
                "entry point {name}: 'fours by_model' leaves the quads to the shader model, which the front half never writes"
            ));
        }
        let count = m.funcs.get(e.func).map_or(0, |f| f.params.len());
        let mut seen = Set::new();
        let is_own = |p: &EntryParam| match *p {
            EntryParam::Varying(i) => (i as usize) < count && seen.insert(i),
            EntryParam::Uniform(_) => true,
        };
        if !e.params.iter().all(is_own) {
            problems.push(text!(
                "entry point {}: 'params' names something that is no parameter of the function, or names one twice",
                names.get(e.name)
            ));
        }
    }
    problems
}

/// A set that a block imports although nobody knows what its instructions do, so that nobody could read the code.
fn unknown_set(m: &Module<Mono>, names: &Names) -> Option<Text> {
    let bodies = m.funcs.iter().map(|(_, f)| &f.body);
    let insts = bodies.flat_map(|b| b.order.as_slice().iter().map(|&i| &b.insts[i]));
    let blocks = insts.filter(|i| i.op == Op::Asm);
    let mut blocks = blocks.filter_map(|i| Block::read(names.get(Name(i.data))));
    blocks.find_map(|b| {
        let mut sets = b.lines.iter().filter_map(|l| l.import());
        sets.find(|s| spirv::set_of(s).is_none()).map(Text::from)
    })
}

/// Whether a global is in the memory in which the front half puts one of its kind.
fn is_where_it_belongs(m: &Module<Mono>, g: &Global) -> bool {
    use Space::*;
    match g.kind {
        // An array of resources can be in either.
        GlobalKind::Param => match g.space {
            Handle => m.has_resource(g.ty),
            Uniform => !m.ty(g.ty).is_resource(),
            _ => false,
        },
        GlobalKind::Shared => g.space == Shared,
        GlobalKind::Const | GlobalKind::Specialization(_) => g.space == Private,
        // Shaders that rays run exchange these with each other.
        GlobalKind::Static => matches!(
            g.space,
            Private
                | RayPayload
                | RayPayloadIn
                | CallableData
                | CallableDataIn
                | HitAttribute
                | HitObjectAttribute
        ),
        GlobalKind::Heap | GlobalKind::Input | GlobalKind::Output => false,
    }
}

/// What a line has besides the space around it. The first line has the number 0.
fn line(start: Loc, text: &str, number: usize) -> Span {
    let mut lines = text.split('\n');
    let before: usize = lines.by_ref().take(number).map(|l| l.len() + 1).sum();
    let line = lines.next().unwrap_or_default();
    let space = line.len() - line.trim_start().len();
    let before = before.min(text.len());
    Span::at(start.offset(before + space), line.trim().len())
}
