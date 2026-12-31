//! `spirv_asm { ... }`: which instructions stand there, and what they take from the program.
//!
//! The block becomes one instruction, [`Op::Asm`], whose text a [`Block`] describes.
//! Everything that the grammar of SPIR-V says about an instruction is checked here, where the source is at hand.
//! What upstream looks at is reported first and under its numbers. It writes the rest into the module as it is, where only the validator finds it.

use crate::check::Fx;
use crate::near::distance;
use crate::tree::*;
use crate::world::*;
use slag_base::{Code, Diag, List, Map, Name, Set, Severity, Span, Text, text};
use slag_ir::spirv::grammar::{self, kind};
use slag_ir::spirv::{self, Block, Line, Location, Opcode, Part, Target, Walk};
use slag_ir::{Op, TermId};
use slag_syntax::{AsmId, AsmInst, AsmLocation, AsmOperand, AsmOperandKind as K};

/// An operand is of another kind than the instruction needs at its place.
const WRONG_KIND: Code = Code::own(202);

/// Instructions that would change the order in which code runs, or that belong to a module and not to a function.
///
/// A return would leave the function that the block ends up in, which is another one when its own is inlined.
pub const REFUSED: [&str; 19] = [
    "Label",
    "Branch",
    "BranchConditional",
    "Switch",
    "Phi",
    "SelectionMerge",
    "LoopMerge",
    "Return",
    "ReturnValue",
    "Function",
    "FunctionParameter",
    "FunctionEnd",
    "FunctionCall",
    "EntryPoint",
    "MemoryModel",
    "Source",
    "SourceContinued",
    "SourceExtension",
    "ModuleProcessed",
];

/// What the operands of `__truncate` are.
const TRUNCATE: [u8; 4] = [
    kind::IdResultType,
    kind::IdResult,
    kind::IdResultType,
    kind::IdRef,
];

#[derive(Default)]
struct Checking {
    defined: Set<Name>,
    args: List<NodeId>,
    lines: List<Line>,
    /// The sets of extended instructions that the block imports, by the name of their id.
    sets: Map<Name, spirv::Set>,
    /// The ids that stand for types.
    types: Set<Name>,
    /// Something is wrong that has been reported.
    failed: bool,
    /// What upstream would not have found. It is reported only when nothing else is wrong, because it may only be a consequence.
    late: List<Diag>,
}

/// What follows the opcode, and what is expected there.
enum Expected {
    Grammar(Walk),
    Listed(&'static [u8]),
}

impl Expected {
    fn take(&mut self) -> Option<u8> {
        match self {
            Expected::Grammar(w) => w.take(),
            Expected::Listed(kinds) => {
                let (first, rest) = kinds.split_first()?;
                *kinds = rest;
                Some(*first)
            }
        }
    }
    fn is_done(&self) -> bool {
        match self {
            Expected::Grammar(w) => w.is_done(),
            Expected::Listed(kinds) => kinds.is_empty(),
        }
    }
}

/// The instruction around an operand.
struct Around<'a> {
    opcode: Opcode,
    /// As the source writes it.
    name: &'a str,
    span: Span,
    is_last: bool,
    /// The operand is the first one.
    is_first: bool,
    /// Nothing before the '=' says which type the result has, though the instruction wants one.
    lacks_type: bool,
}

/// Whether an instruction may name a type where others need a value.
fn takes_types(name: &str) -> bool {
    let all = ["Name", "MemberName", "ExtInst", "SizeOf"];
    name.starts_with("Type")
        || name.starts_with("CooperativeMatrixLength")
        || ["Decorate", "Untyped", "ConstantSizeOf"]
            .iter()
            .any(|n| name.contains(n))
        || all.contains(&name)
}

/// Whether `OpSpecConstantOp` can do what an instruction does. OpenCL knows a few more.
fn computes_constants(number: u32) -> bool {
    let name = spirv::op_row(number).map_or("", |r| r.name);
    let all = "SConvert UConvert FConvert QuantizeToF16 SNegate Not IAdd ISub IMul UDiv SDiv UMod SRem SMod \
        ShiftRightLogical ShiftRightArithmetic ShiftLeftLogical BitwiseOr BitwiseXor BitwiseAnd \
        VectorShuffle CompositeExtract CompositeInsert Select \
        LogicalOr LogicalAnd LogicalNot LogicalEqual LogicalNotEqual \
        IEqual INotEqual ULessThan SLessThan UGreaterThan SGreaterThan \
        ULessThanEqual SLessThanEqual UGreaterThanEqual SGreaterThanEqual \
        CooperativeMatrixLengthKHR CooperativeMatrixLengthNV";
    all.split_whitespace().any(|n| n == name)
}

impl Fx<'_> {
    pub(crate) fn spirv_asm(&mut self, block: AsmId, span: Span) -> Res<NodeId> {
        let ast = self.ast.clone();
        let insts = ast.asm.insts.slice(ast.asm.blocks[block].insts);
        let mut c = Checking::default();
        let mut ty = TermId::VOID;
        for (n, i) in insts.iter().enumerate() {
            let operands = List::from(ast.asm.operands.slice(i.operands));
            let last = (n + 1 == insts.len()).then_some(());
            if let Some(t) = self.asm_inst(&mut c, i, operands, last.is_some())? {
                ty = t;
            }
        }
        if !c.failed {
            c.failed = !c.late.is_empty();
            for d in c.late {
                self.report(d);
            }
        }
        if c.failed {
            return Ok(self.error_node(span));
        }
        let code = Block {
            lines: c.lines,
            assumes_valid: ast.asm.blocks[block].assume_valid,
            call: None,
        }
        .write();
        let data = self.w.names.add(&code).0;
        let args = self.refs(&c.args);
        let kind = NodeKind::Op {
            op: Op::Asm,
            data,
            args,
        };
        Ok(self.node(kind, ty, span))
    }

    /// Checks one instruction. Gives the type of the block when it is the one that decides about it.
    fn asm_inst(
        &mut self,
        c: &mut Checking,
        i: &AsmInst,
        mut operands: List<AsmOperand>,
        is_last: bool,
    ) -> Res<Option<TermId>> {
        c.failed |= i.is_broken;
        let Some((opcode, pattern)) = self.asm_opcode(i) else {
            c.failed = true;
            // Whoever uses the result has made no mistake of their own.
            if let Some(K::Id(n)) = i.result.map(|r| r.kind) {
                c.defined.insert(n);
            }
            return Ok(None);
        };
        let name = text!("{}", self.asm_spelling(i, opcode));
        let mut around = Around {
            opcode,
            name: &name,
            span: i.opcode.span,
            is_last,
            is_first: true,
            lacks_type: false,
        };
        let outline = match opcode {
            Opcode::Op(_) => spirv::outline(pattern),
            Opcode::Truncate => spirv::Outline {
                has_type: true,
                result: Some(1),
                most: Some(TRUNCATE.len()),
            },
        };
        let could_be_type = |o: &AsmOperand| {
            !matches!(
                o.kind,
                K::Value(_) | K::Address(_) | K::Immediate(_) | K::Int(_) | K::Word(_)
            )
        };
        around.lacks_type =
            outline.has_type && i.ty.is_none() && !operands.first().is_some_and(could_be_type);
        if let (Some(r), None) = (i.result, outline.result) {
            c.failed = true;
            let d = Diag::error(29117, r.span, text!("{name} gives no result"));
            self.report(d.help(text!("write '{name}' without a name and '=' in front")));
            return Ok(None);
        }
        if let (Some(t), false) = (i.ty, outline.has_type) {
            c.failed = true;
            let d = Diag::error(
                29105,
                t.span,
                text!("the result of {name} has no type of its own"),
            );
            self.report(d.help(text!("write '... = {name} ...' without ':' and a type")));
        }
        let given = operands.iter().filter(|o| !o.is_joined).count();
        if let Some(most) = outline.most
            && let Some(at) = nth(&operands, most)
            && self.is_next_instruction(&operands, at, i.is_broken)
        {
            let what = text!(
                "{name} takes at most {most} operands, and this looks like the next instruction"
            );
            let d = Diag::warning(29106, operands[at].first, what);
            self.report(d.help("write ';' after each instruction"));
        }
        if outline.most == Some(0) && given > 0 {
            c.failed = true;
            let d = Diag::error(29118, i.opcode.span, text!("{name} takes no operands"));
            self.report(d.help("remove what follows it"));
            return Ok(None);
        }
        if REFUSED.contains(&opcode.name()) {
            c.failed = true;
            let what = text!("{name} in 'spirv_asm'");
            let help = "write calls, jumps and returns in Slang, and what a module declares as options and attributes";
            self.report(Diag::unsupported(i.opcode.span, what, help));
            return Ok(None);
        }
        if let Some(t) = i.ty.filter(|_| outline.has_type) {
            operands.insert(0, t);
        }
        if let (Some(r), Some(at)) = (i.result, outline.result)
            && let Some(at) = nth(&operands, at)
                .or((given + i.ty.is_some() as usize == at).then_some(operands.len()))
        {
            operands.insert(at, r);
        }
        let result = outline.result.map(|at| nth(&operands, at));
        if result == Some(None) {
            c.failed = true;
            self.report(too_few(&around));
            return Ok(None);
        }
        let result = result.flatten();
        if let Some(at) = result {
            let id = match operands[at].kind {
                K::Id(n) => n,
                K::Result => self.w.names.add("result"),
                _ => Name::NONE,
            };
            if !id.is_none() && !c.defined.insert(id) {
                c.failed = true;
                let id = text!("{}", self.w.name(id));
                let what = text!("'%{id}' has got its value already");
                let d = Diag::error(29113, i.opcode.span, what);
                self.report(d.help("give this result another name"));
                return Ok(None);
            }
        }
        if ["TypeArray", "TypeRuntimeArray", "TypePointer"].contains(&opcode.name()) {
            let what = text!("{name} knows nothing of the layout that Slang gives to memory");
            let d = Diag::warning(29116, i.opcode.span, what);
            self.report(d.help("write '$$T' for a type of the program, and '$x' or '&x' for something that has a place in memory"));
        }

        let mut expected = match opcode {
            Opcode::Op(_) => Expected::Grammar(Walk::new(pattern)),
            Opcode::Truncate => Expected::Listed(&TRUNCATE),
        };
        let mut line = Line {
            op: opcode,
            target: None,
            parts: List::new(),
        };
        let mut set = None;
        let mut ty = None;
        // Which operands there may be is not known behind a value that a generic argument decides.
        let mut is_loose = false;
        let mut at = 0;
        while at < operands.len() {
            let len = 1 + operands[at + 1..]
                .iter()
                .take_while(|o| o.is_joined)
                .count();
            let group = List::from(&operands[at..at + len]);
            let kind = expected.take();
            around.is_first = at == 0;
            if result == Some(at) {
                line.target = self.asm_target(c, &group[0], &around);
                at += len;
                continue;
            }
            let Some(part) = self.asm_operand(c, &group, kind, set, &around)? else {
                at += len;
                continue;
            };
            if at == 0
                && let Part::Type(n) = part
                && matches!(operands.get(1).map(|o| o.kind), Some(K::Result))
                && is_last
            {
                ty = self.asm_type(c, n);
            }
            let part = match kind {
                Some(k) => self.asm_fitting(c, part, k, group[0].span, &around),
                None if is_loose => Some(part),
                None => {
                    c.late.push(
                        Diag::error(
                            29106,
                            group[0].span,
                            text!("{name} does not take this operand"),
                        )
                        .help("remove it, or write ';' before the next instruction"),
                    );
                    None
                }
            };
            // The instruction that says what follows is not the right one.
            is_loose |= kind == Some(kind::LiteralSpecConstantOpInteger) && part.is_none();
            if let (Some(k), Some(part), Expected::Grammar(w)) = (kind, &part, &mut expected) {
                match (k, part) {
                    (kind::LiteralExtInstInteger, &Part::Number(n)) => match set {
                        Some(s) if !spirv::is_extended(s, n) => {
                            is_loose = true;
                            let what = spirv::no_instruction(s, n);
                            let d = Diag::new(Severity::Error, WRONG_KIND, group[0].span, what);
                            c.late.push(d.help("write the name of the instruction, or the number from the specification of the set"));
                        }
                        Some(s) => w.extended(s, n),
                        None => is_loose = true,
                    },
                    (kind::LiteralSpecConstantOpInteger, &Part::Number(n)) => w.computed(n),
                    (k, &Part::Number(n)) => w.value(k, n),
                    (k, Part::Immediate(_)) if spirv::is_enum(k) => is_loose = true,
                    (kind::LiteralExtInstInteger, Part::Immediate(_)) => is_loose = true,
                    (kind::IdRef, Part::Id(_)) if let K::Id(n) = group[0].kind => {
                        set = c.sets.get(&n).copied().or(set);
                    }
                    (kind::LiteralString, Part::Str(s)) if opcode.name() == "ExtInstImport" => {
                        self.asm_import(c, s, &operands[0], &group[0]);
                    }
                    (_, Part::Glsl450) => set = spirv::set_of("GLSL.std.450"),
                    (_, Part::DebugPrintf) => set = spirv::set_of("NonSemantic.DebugPrintf"),
                    _ => {}
                }
                if opcode.name() == "ExtInst"
                    && w.peek() == Some(kind::LiteralExtInstInteger)
                    && set.is_none()
                {
                    let what = text!("{name} needs a set of instructions here");
                    let d = Diag::new(Severity::Error, WRONG_KIND, group[0].span, what);
                    c.late
                        .push(d.help("write 'glsl450', or the '%name' of an OpExtInstImport"));
                }
            }
            line.parts.extend(part);
            at += len;
        }
        if !is_loose && !expected.is_done() && !i.is_broken {
            c.late.push(too_few(&around));
        }
        // The grammar lets the path of a part be empty, and only the text of the specification does not.
        let given = operands.len() - result.is_some() as usize;
        let has_no_path = match opcode.name() {
            "CompositeExtract" => given == 2,
            "CompositeInsert" => given == 3,
            _ => false,
        };
        if has_no_path {
            c.late.push(too_few(&around));
        }
        let is_mode = matches!(opcode.name(), "ExecutionMode" | "ExecutionModeId");
        if let Some(first) = operands.first().filter(|_| is_mode)
            && !matches!(first.kind, K::EntryPoint)
        {
            let what = text!("{name} is about an entry point, which has no other name here");
            let d = Diag::new(Severity::Error, WRONG_KIND, first.span, what);
            c.late
                .push(d.help("write '__entryPoint' for each entry point that runs this code"));
        }
        if let (Some(Target::Id(id)), true) = (&line.target, opcode.name().starts_with("Type")) {
            c.types.insert(self.w.names.add(id));
        }
        c.lines.push(line);
        Ok(ty)
    }

    /// The instruction and the pattern of its operands.
    fn asm_opcode(&mut self, i: &AsmInst) -> Option<(Opcode, u16)> {
        let found = match i.opcode.kind {
            K::Truncate => return Some((Opcode::Truncate, 0)),
            K::Word(n) => {
                let word = self.w.name(n).strip_prefix("Op");
                word.and_then(spirv::op_named)
            }
            K::Int(n) => u32::try_from(n)
                .ok()
                .and_then(|n| Some((n, spirv::op_row(n)?.pattern))),
            _ => None,
        };
        if let Some((op, pattern)) = found {
            return Some((Opcode::Op(op as u16), pattern));
        }
        // Upstream has read more of the instruction by then, and shows its start.
        let at = i.result.map_or(i.opcode.span, |r| r.span);
        let mut d = Diag::error(29100, at, "");
        match i.opcode.kind {
            K::Word(n) => {
                let word = self.w.name(n);
                d.message = text!("SPIR-V has no instruction '{word}'");
                let all = grammar::OPS.iter().map(|r| spirv::name(r.1));
                if let Some(near) = nearest(word.strip_prefix("Op").unwrap_or(word), all) {
                    let near = text!("Op{near}");
                    d = d
                        .help(text!("did you mean '{near}'?"))
                        .fix(i.opcode.span, near);
                }
            }
            K::Int(n) => d.message = text!("SPIR-V has no instruction with the number {n}"),
            _ => {
                d.message = "an instruction has to start with its name".into();
                d = d.help("write 'OpName operands;' or '%id = OpName operands;'");
            }
        }
        if at != i.opcode.span {
            d = d.label(i.opcode.span, "this is not an instruction");
        }
        self.report(d);
        None
    }
    fn asm_spelling(&self, i: &AsmInst, op: Opcode) -> Text {
        match i.opcode.kind {
            K::Word(n) => Text::from(self.w.name(n)),
            K::Truncate => "__truncate".into(),
            _ => text!("Op{}", op.name()),
        }
    }
    /// Whether the operand at `at` looks as if a semicolon were missing before it.
    fn is_next_instruction(&self, operands: &[AsmOperand], at: usize, is_broken: bool) -> bool {
        match operands[at].kind {
            K::Word(n) => self.w.name(n).starts_with("Op"),
            // The `=` or `:` behind it could not be read.
            K::Id(_) => is_broken && at + 1 == operands.len(),
            _ => false,
        }
    }

    /// Remembers which set of extended instructions an id stands for.
    fn asm_import(&mut self, c: &mut Checking, name: &str, id: &AsmOperand, o: &AsmOperand) {
        match (spirv::set_of(name), id.kind) {
            (Some(set), K::Id(n)) => {
                c.sets.insert(n, set);
            }
            (Some(_), _) => {}
            (None, _) => {
                let what = text!("there is no set of extended instructions '{name}'");
                let d = Diag::new(Severity::Error, WRONG_KIND, o.span, what);
                c.late.push(d.help("write a known one, such as \"GLSL.std.450\", or one that starts with \"NonSemantic.\""));
            }
        }
    }

    fn asm_target(&mut self, c: &mut Checking, o: &AsmOperand, i: &Around) -> Option<Target> {
        match o.kind {
            K::Id(n) => Some(Target::Id(Text::from(self.w.name(n)))),
            K::Result => {
                if !i.is_last {
                    let what = "'result' stands for the value of the block, which the last instruction gives";
                    let copy = "end the block with an OpCopyObject that gives 'result'";
                    let d = Diag::error(29101, o.span, what);
                    self.report(d.note_code(29102, Span::NONE, copy));
                }
                Some(Target::Result)
            }
            _ => {
                let what = text!("{} gives a result, which needs a name here", i.name);
                let d = Diag::new(Severity::Error, WRONG_KIND, o.span, what);
                c.late
                    .push(d.help("write '%name', or 'result' in the last instruction"));
                None
            }
        }
    }
    fn asm_type(&self, c: &Checking, n: u32) -> Option<TermId> {
        match self.t.nodes[c.args[n as usize]].kind {
            NodeKind::Type(t) => Some(t),
            _ => None,
        }
    }

    /// Checks an operand, or several that `|` joins. `None` when it is wrong.
    fn asm_operand(
        &mut self,
        c: &mut Checking,
        group: &[AsmOperand],
        kind: Option<u8>,
        set: Option<spirv::Set>,
        i: &Around,
    ) -> Res<Option<Part>> {
        let first = &group[0];
        let mut number = 0;
        let mut is_number = true;
        for o in group {
            match o.kind {
                K::Int(n) if n > u32::MAX as u64 => {
                    c.failed = true;
                    let d = Diag::error(29109, o.span, "a number has to fit into 32 bits here");
                    let help = "the largest one is 0xffffffff; make larger numbers from a value of the program with '$'";
                    self.report(d.help(help));
                    return Ok(None);
                }
                K::Int(n) => number |= n as u32,
                K::Word(n) => {
                    let Some(n) = self.asm_word(n, kind, set, i) else {
                        c.failed = true;
                        self.asm_unknown(o, n, kind);
                        return Ok(None);
                    };
                    number |= n;
                }
                _ => is_number = false,
            }
        }
        if is_number {
            return Ok(Some(Part::Number(number)));
        }
        if group.len() > 1 {
            c.failed = true;
            let d = Diag::error(
                29108,
                first.span,
                "'|' joins only numbers and names of SPIR-V",
            );
            self.report(d.help("compute the value outside of the block, and write '$(a | b)'"));
            return Ok(None);
        }
        let part = match first.kind {
            K::Id(n) => {
                let name = Text::from(self.w.name(n));
                if !c.defined.contains(&n) {
                    c.failed = true;
                    let what = text!("'%{name}' has no value here");
                    let d = Diag::error(29114, first.span, what);
                    let help = text!(
                        "an instruction before this one has to give it, as in '%{name} = ...;'. A variable of the program is written '${name}'"
                    );
                    self.report(d.help(help));
                    return Ok(None);
                }
                Part::Id(name)
            }
            K::Str(s) => Part::Str(Text::from(self.w.name(s))),
            K::EntryPoint => Part::EntryPoint,
            K::Glsl450 => Part::Glsl450,
            K::DebugPrintf => Part::DebugPrintf,
            K::Type(e) => Part::Type(self.asm_type_operand(c, e)?),
            K::SampledType(e) => Part::SampledType(self.asm_type_operand(c, e)?),
            K::ImageType(e) | K::SampledImageType(e) => {
                let n = self.asm_value(c, e)?;
                let n = push(c, n);
                match first.kind {
                    K::ImageType(_) => Part::ImageType(n),
                    _ => Part::SampledImageType(n),
                }
            }
            K::BuiltIn { name, ty } => {
                let ty = self.asm_type_operand(c, ty)?;
                let Some((n, _)) = spirv::enum_named(kind::BuiltIn, self.w.name(name)) else {
                    c.failed = true;
                    self.asm_unknown(first, name, Some(kind::BuiltIn));
                    return Ok(None);
                };
                Part::BuiltIn(n, ty)
            }
            K::Value(e) => {
                let n = self.asm_value(c, e)?;
                Part::Value(push(c, n))
            }
            K::ConvertTexel(e) => {
                let n = self.asm_value(c, e)?;
                Part::Texel(push(c, n))
            }
            K::Immediate(e) => {
                let mut n = self.asm_value(c, e)?;
                let ty = self.ty(n);
                if let Some(value) = self.fold(n)? {
                    n = self.constant_node(value, ty, first.span);
                } else if self.is_error(n) {
                    return Ok(None);
                }
                // Another one may still become known when the function stands in the place of its call, so the emitters look at it again.
                Part::Immediate(push(c, n))
            }
            K::Location(what, e) => {
                let n = self.asm_constant(c, e, first.span)?;
                let what = match what {
                    AsmLocation::Payload => Location::Payload,
                    AsmLocation::Attribute => Location::Attribute,
                    AsmLocation::Callable => Location::Callable,
                };
                Part::Location(what, push(c, n))
            }
            K::Address(e) => {
                let mut n = self.asm_value(c, e)?;
                let (ty, span) = (self.ty(n), self.span(n));
                if self.t.nodes[n].place == Place::Var || self.is_in_buffer(n) {
                    n = self.node(NodeKind::PlaceOf(n), ty, span);
                } else if !self.is_error(n) {
                    // This is an error only for a target that needs the address.
                    let what = "this has no address that SPIR-V could use";
                    let code = Code::upstream(29103);
                    let d = Diag::new(Severity::Note, code, span, what);
                    self.report(d.help("write '$' for the value, or store it in a variable first"));
                }
                Part::Address(push(c, n))
            }
            K::Result => {
                if !i.is_last {
                    self.asm_target(c, first, i);
                    return Ok(None);
                }
                let what = "'result' stands only for what the last instruction gives";
                let d = Diag::new(Severity::Error, WRONG_KIND, first.span, what);
                c.late.push(d.help("give that value a name with '%name = ...;', and copy it into 'result' with OpCopyObject at the end"));
                return Ok(None);
            }
            K::Truncate => {
                c.failed = true;
                let d = Diag::error(
                    29107,
                    first.span,
                    "'__truncate' stands in the place of an instruction, and is no operand",
                );
                self.report(d);
                return Ok(None);
            }
            K::Int(_) | K::Word(_) => return Ok(None),
        };
        Ok(Some(part))
    }
    /// The number that a name stands for at a place that wants an operand of this kind.
    fn asm_word(
        &self,
        n: Name,
        kind: Option<u8>,
        set: Option<spirv::Set>,
        i: &Around,
    ) -> Option<u32> {
        let word = self.w.name(n);
        let of_kind = kind.and_then(|k| spirv::enum_named(spirv::kind_of_constant(k), word));
        let extended = || {
            let glsl = spirv::set_of("GLSL.std.450");
            let set = set.or(glsl).filter(|_| i.opcode.name() == "ExtInst")?;
            Some(spirv::ext_named(set, word)?.0)
        };
        // The number of an instruction would be that of some enumerant that nobody meant.
        let is_enum = kind.is_some_and(|k| spirv::is_enum(spirv::kind_of_constant(k)));
        let instruction = || {
            let word = word.strip_prefix("Op").filter(|_| !is_enum)?;
            Some(spirv::op_named(word)?.0)
        };
        of_kind
            .map(|r| r.0)
            .or_else(|| spirv::enum_with_kind(word))
            .or_else(instruction)
            .or_else(extended)
    }
    /// Whether something is a part of a constant buffer, which has an address though nobody can assign to it.
    fn is_in_buffer(&self, mut n: NodeId) -> bool {
        loop {
            n = match self.t.nodes[n].kind {
                NodeKind::Field { base, .. }
                | NodeKind::Part { base, .. }
                | NodeKind::Index { base, .. }
                | NodeKind::Super(base) => base,
                NodeKind::Deref(base) => return self.w.buffer_content(self.ty(base)).is_some(),
                _ => return false,
            };
        }
    }
    fn asm_unknown(&mut self, o: &AsmOperand, n: Name, kind: Option<u8>) {
        let word = Text::from(self.w.name(n));
        let kind = kind.map(spirv::kind_of_constant);
        let named = kind.filter(|k| spirv::is_enum(*k)).map(spirv::kind_name);
        let what = match named {
            Some(k) => text!("SPIR-V has no {k} '{word}'"),
            None => text!("SPIR-V knows no '{word}'"),
        };
        let mut d = Diag::error(29107, o.span, what);
        let near = kind.and_then(|k| nearest(&word, spirv::enum_names(k)));
        let ops = grammar::OPS.iter().map(|r| spirv::name(r.1));
        d = match near {
            Some(near) => d.help(text!("did you mean '{near}'?")).fix(o.span, near),
            None if kind == Some(kind::LiteralSpecConstantOpInteger) => match nearest(&word, ops) {
                Some(near) => d
                    .help(text!("did you mean 'Op{near}'?"))
                    .fix(o.span, text!("Op{near}")),
                None => d.help("name the instruction that computes the constant, such as 'OpIAdd'"),
            },
            None if kind == Some(kind::LiteralString) => {
                d.help(text!("a text stands in quotes, as in \"{word}\""))
            }
            None => d.help(text!(
                "write '${word}' for a variable of the program, and '%{word}' for the result of another instruction"
            )),
        };
        self.report(d);
    }
    fn asm_type_operand(&mut self, c: &mut Checking, e: slag_syntax::ExprId) -> Res<u32> {
        let t = self.value_type(e)?;
        c.failed |= t == TermId::ERROR;
        let n = self.node(NodeKind::Type(t), TermId::TYPE, self.ast.expr_spans[e]);
        Ok(push(c, n))
    }
    fn asm_value(&mut self, c: &mut Checking, e: slag_syntax::ExprId) -> Res<NodeId> {
        let n = self.value(e)?;
        c.failed |= self.is_error(n);
        if self.ty(n) == TermId::VOID {
            let d = Diag::new(
                Severity::Error,
                WRONG_KIND,
                self.span(n),
                "this has no value that an instruction could use",
            );
            c.late.push(d.help("call the function before the block"));
        }
        Ok(n)
    }
    /// A number that is part of the instruction, so it has to be known when the program is compiled.
    fn asm_constant(
        &mut self,
        c: &mut Checking,
        e: slag_syntax::ExprId,
        span: Span,
    ) -> Res<NodeId> {
        let n = self.asm_value(c, e)?;
        if self.is_error(n) {
            return Ok(n);
        }
        let ty = self.ty(n);
        match self.fold(n)? {
            Some(value) => Ok(self.constant_node(value, ty, span)),
            None => {
                let what =
                    "this has to be a constant, because it becomes a part of the instruction";
                let d = Diag::new(Severity::Error, WRONG_KIND, span, what);
                c.late
                    .push(d.help("write a number, or the name of a 'static const' integer"));
                Ok(self.error_node(span))
            }
        }
    }

    /// Makes an operand what the place wants, or says why that does not work.
    fn asm_fitting(
        &mut self,
        c: &mut Checking,
        part: Part,
        k: u8,
        span: Span,
        i: &Around,
    ) -> Option<Part> {
        use Part::*;
        let is_type = matches!(
            part,
            Type(_) | SampledType(_) | ImageType(_) | SampledImageType(_)
        );
        let is_type = is_type
            || matches!(&part, Id(id) if self.w.names.lookup(id).is_some_and(|n| c.types.contains(&n)));
        let is_literal = matches!(part, Number(_) | Immediate(_));
        let name = i.opcode.name();
        let has_entry =
            name.starts_with("ExecutionMode") || name == "Name" || name.contains("Decorate");
        let (fits, wanted) = match k {
            kind::IdResultType => (is_type, "a type like '$$float4'"),
            kind::IdRef if i.is_first && name.starts_with("Type") => {
                (is_type, "a type like '$$float4'")
            }
            kind::IdRef if matches!(part, EntryPoint) && !has_entry => (false, "a value"),
            kind::IdScope | kind::IdMemorySemantics => {
                // Bits 1 to 4 are the orders, of which there can be only one.
                let is_order = |n: u32| k == kind::IdScope || (n & 0x1e).count_ones() < 2;
                if let Number(n) = part
                    && spirv::is_value(spirv::kind_of_constant(k), n)
                    && is_order(n)
                {
                    return Some(Constant(n));
                }
                (
                    !is_type && !is_literal && !matches!(part, Str(_) | Address(_)),
                    match k {
                        kind::IdScope => "a scope like 'Workgroup'",
                        _ => {
                            "one order with kinds of memory, like 'AcquireRelease | UniformMemory'"
                        }
                    },
                )
            }
            kind::IdRef => (
                !is_literal && !matches!(part, Str(_)) && (!is_type || takes_types(name)),
                "a value: '$x' of the program, or '%x' of another instruction",
            ),
            kind::LiteralString => (matches!(part, Str(_)), "a text in quotes"),
            _ if spirv::is_enum(k) => (
                match part {
                    Number(n) => spirv::is_value(k, n),
                    _ => is_literal,
                },
                "a name of SPIR-V",
            ),
            kind::LiteralSpecConstantOpInteger => (
                matches!(part, Number(n) if computes_constants(n)),
                "an instruction that can compute a constant, such as 'OpIAdd'",
            ),
            _ => (is_literal, "a number"),
        };
        if fits {
            return Some(part);
        }
        let mut d = Diag::new(
            Severity::Error,
            WRONG_KIND,
            span,
            text!("{} needs {wanted} here", i.name),
        );
        if let (Number(n), kind::IdRef) = (&part, k) {
            d = d.help(text!(
                "'$({n})' is a constant of the program with this value"
            ));
        } else if spirv::is_enum(k) {
            d = d.help(text!("it takes a value of {}", spirv::kind_name(k)));
        } else if matches!(part, Value(_)) && k == kind::LiteralInteger {
            d = d.help("'!x' writes the value of a constant into the instruction");
        }
        d = d.label(i.span, "this instruction needs it");
        c.late.push(d);
        None
    }
}

fn push(c: &mut Checking, n: NodeId) -> u32 {
    c.args.push(n);
    c.args.len() as u32 - 1
}

fn too_few(i: &Around) -> Diag {
    let what = text!("{} needs more operands", i.name);
    let d = Diag::error(29112, i.span, what);
    match i.lacks_type {
        true => d.help(text!(
            "the type of the result is one of them, as in '%x:$$float = {} ...'",
            i.name
        )),
        false => {
            d.help("the specification of SPIR-V lists them; 'result' or a '%name' counts as one")
        }
    }
}

/// Where the operand with this number starts, counting those as one that `|` joins.
fn nth(operands: &[AsmOperand], n: usize) -> Option<usize> {
    let firsts = operands.iter().enumerate().filter(|(_, o)| !o.is_joined);
    { firsts }.nth(n).map(|(at, _)| at)
}

/// The name that differs least from one that nobody knows.
pub(crate) fn nearest(
    wanted: &str,
    all: impl Iterator<Item = &'static str>,
) -> Option<&'static str> {
    let limit = if wanted.len() < 5 { 1 } else { 2 };
    let near = all.filter_map(|n| match n == wanted {
        true => Some((0, n)),
        false => Some((distance(wanted, n, limit)?, n)),
    });
    Some(near.min_by_key(|n| n.0)?.1)
}
