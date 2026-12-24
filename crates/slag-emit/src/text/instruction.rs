//! Functions of GLSL that are one instruction of SPIR-V.
//!
//! GLSL declares such a function without a body, and says in front of it which instruction it is.
//! What the instruction needs from the module stands there too, because no compiler of GLSL adds it by itself.

use super::Emitter;
use super::expr::Expr;
use crate::spirv::{
    AGAINST_VULKAN, ELSEWHERE, Handed, MISFIT, OWN_MEMORY, OWN_MEMORY_HELP, wrong_call,
};
use slag_base::{Code, Diag, List, Name, Severity, Span, Text, text};
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Block, Line, Opcode, Part};
use slag_ir::*;

/// The set of extended instructions that a line names, or nothing for an instruction of SPIR-V itself.
fn set_of<'b>(b: &'b Block, line: &Line) -> &'b str {
    match (line.parts.get(1), b.lines[0].parts.first()) {
        _ if line.op.name() != "ExtInst" => "",
        (Some(Part::Glsl450), _) => "GLSL.std.450",
        (Some(Part::DebugPrintf), _) => "NonSemantic.DebugPrintf",
        (_, Some(Part::Str(s))) => s,
        _ => "",
    }
}

impl Emitter<'_> {
    /// Calls the function that a block with one instruction stands for.
    pub fn declared_instruction(&mut self, i: InstId) {
        let body = self.body();
        let block = Block::read(self.names.get(Name(body.insts[i].data))).unwrap_or_default();
        let (Some(called), Some(line)) = (&block.call, block.lines.last()) else {
            return self.unsupported("a 'spirv_asm' block in GLSL");
        };
        let Opcode::Op(op) = line.op else { return };
        let set = set_of(&block, line);
        let args = body.args(i);
        let mut is_good = self.fits(called, line, set, args);
        self.extension("GL_EXT_spirv_intrinsics");
        let (mut params, mut passed): (List<Text>, List<Text>) = (List::new(), List::new());
        for p in &line.parts {
            let (at, word) = match *p {
                Part::Address(at) => (at, "spirv_by_reference "),
                Part::Immediate(at) => (at, "spirv_literal "),
                Part::Value(at) => (at, ""),
                _ => continue,
            };
            let v = args[at as usize];
            let name = self.type_of_operand(v);
            params.push(text!("{word}{name} _{}", params.len()));
            passed.push(self.passed(v, called).arg(self.lang));
        }
        let mut words = List::new();
        if set.is_empty() {
            is_good &= self.needs_of(op, line, &mut words);
            words.push(text!("id = {op}"));
        } else {
            let number = line.parts.iter().find_map(|p| match p {
                Part::Number(n) => Some(*n),
                _ => None,
            });
            words.push(text!("id = {}", number.unwrap_or(0)));
            words.push(text!("set = \"{set}\""));
        }
        let result = body.result(i);
        if !is_good {
            // Whoever uses the value finds one, so nothing else is wrong.
            if let Some(v) = result {
                self.name_value(v, Expr::atom("0"), false);
            }
            return;
        }
        let ty = match result {
            Some(v) => self.type_name(body.values[v]),
            None => "void".into(),
        };
        let words = Text::joined(&words, ", ");
        let params = Text::joined(&params, ", ");
        // Two functions with one name have to be the same instruction in GLSL, so each has a name of its own.
        let key = text!("{called} {words} {ty} {params}");
        let name = match self.instructions.get(&key) {
            Some(name) => name.clone(),
            None => {
                let name = self.namer.fresh(called);
                self.decls.push_str(&text!(
                    "spirv_instruction({words})\n{ty} {name}({params});\n\n"
                ));
                self.instructions.insert(key, name.clone());
                name
            }
        };
        let call = Expr::call(&name, &passed);
        match result {
            Some(v) => self.name_value(v, call, false),
            None => self.put(text!("{};", call.text)),
        }
    }
    fn misfit(&mut self, code: Code, what: Text, help: &str) {
        let name = Span::at(self.span.start, 1);
        let d = Diag::new(Severity::Error, code, name, what);
        self.diags.push(d.help(help));
    }
    /// Whether an instruction takes these arguments, and can be a function of GLSL.
    fn fits(&mut self, called: &str, line: &Line, set: &str, args: &[Val]) -> bool {
        let name = line.op.name();
        if line.op.is_end() {
            let what = text!("no function of GLSL can be Op{name}, because nothing runs after it");
            let help = "write 'discard', or give the function a body for GLSL";
            self.misfit(MISFIT, what, help);
            return false;
        }
        let m = self.m;
        let number = |n: u32| match m.consts.get(args[n as usize].as_const()?) {
            Const::Scalar(_, bits) => Some(*bits as u32),
            Const::Zero(_) => Some(0),
            _ => None,
        };
        let is_unknown = |p: &&Part| matches!(p, Part::Immediate(n) if number(*n).is_none());
        if line.parts.iter().any(|p| is_unknown(&p)) {
            let what =
                text!("'{called}' needs a number that is known when the program is compiled");
            self.misfit(MISFIT, what, "pass a literal or a 'static const' variable");
            return false;
        }
        let ty = |n: u32| self.val_type(self.body(), args[n as usize]);
        let is_own = |p: &Part| {
            let Part::Address(n) = *p else { return false };
            let space = match ty(n) {
                Type::Ptr { space, .. } => Some(space),
                _ => None,
            };
            matches!(space, Some(Space::Local | Space::Private))
        };
        if name.starts_with("Atomic") && line.parts.iter().any(is_own) {
            self.misfit(MISFIT, text!("Op{name} {OWN_MEMORY}"), OWN_MEMORY_HELP);
            return false;
        }
        if let Some(w) = wrong_call(m, line, set, ty, number) {
            self.misfit(MISFIT, w.what, &w.help);
            return false;
        }
        if let Some(what) = Handed::of(line.op) {
            let is_fit = |p: &Part| {
                let Part::Address(n) = *p else { return true };
                let global = args[n as usize].as_const().map(|c| m.consts.get(c));
                match global {
                    Some(Const::Global(g)) => {
                        what.location().spaces().contains(&m.globals[*g].space)
                    }
                    _ => false,
                }
            };
            if !line.parts.iter().skip(1).all(is_fit) {
                let (what, help) = what.misfit(name, true);
                self.misfit(MISFIT, what, &help);
                return false;
            }
        }
        true
    }
    /// Collects what the module has to declare for an instruction. `false` when no device has it.
    fn needs_of(&mut self, op: u16, line: &Line, words: &mut List<Text>) -> bool {
        let Some(need) = spirv::op_need(op as u32) else {
            return true;
        };
        let row = |c: u16| spirv::enum_row(kind::Capability, c as u32);
        let named = |c: u16| row(c).map_or("", |r| r.name);
        let mut extensions = List::from([need.extension]);
        // Every shader has these two.
        let is_there = |&c: &u16| matches!(named(c), "Shader" | "Matrix");
        let is_usual = |&c: &u16| !ELSEWHERE.contains(&named(c));
        let mut capability = None;
        if let [first, ..] = *need.capabilities
            && !need.capabilities.iter().any(is_there)
        {
            capability = need.capabilities.iter().copied().find(is_usual);
            if capability.is_none() {
                let what = text!(
                    "Op{} needs the capability '{}', which no device with Vulkan has",
                    line.op.name(),
                    named(first)
                );
                let help = "Vulkan runs shaders, and this is a word of OpenCL";
                self.misfit(AGAINST_VULKAN, what, help);
                return false;
            }
        }
        let own = capability.and_then(|c| spirv::enum_need(kind::Capability, c as u32));
        extensions.extend(own.map(|n| n.extension));
        extensions.dedup();
        extensions.retain(|e| !e.is_empty());
        if !extensions.is_empty() {
            let quoted: List<Text> = extensions.iter().map(|e| text!("\"{e}\"")).collect();
            words.push(text!("extensions = [{}]", Text::joined(&quoted, ", ")));
        }
        if let Some(c) = capability {
            words.push(text!("capabilities = [{c}]"));
        }
        true
    }
    /// The type of a parameter for this value.
    fn type_of_operand(&mut self, v: Val) -> Text {
        let t = self.val_type(self.body(), v);
        if t.is_resource() {
            return self.resource_type(t, None);
        }
        match (t, v.as_value()) {
            (Type::Ptr { to, .. }, _) => self.type_name(to),
            (_, Some(v)) => self.type_name(self.body().values[v]),
            (t, None) => match v.as_const().map(|c| self.m.consts.get(c)) {
                Some(
                    &Const::Composite(t, _)
                    | &Const::Zero(t)
                    | &Const::Undef(t)
                    | &Const::Calc { ty: t, .. },
                ) => self.type_name(t),
                _ => self.shape_name(t),
            },
        }
    }
}
