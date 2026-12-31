//! What the module tells about its source: files, lines, and what the source calls its variables.
//!
//! An entry point has all the functions that it calls inside of it, so there is one subprogram for each, and every place is in it.

use super::build::stored;
use super::debug;
use super::emit::{Emitter, Known};
use super::ir::{self as ll, FnId, InstId as LlInst, Md, MdId, Ty, Value};
use slag_base::*;
use slag_ir::*;

/// `DW_LANG_C_plus_plus`, which is what the tools for DXIL expect.
const LANGUAGE: u64 = 4;
/// The versions of the forms that the records have.
const DWARF_VERSION: u32 = 4;
const RECORD_VERSION: u32 = 3;
/// `DIFlagPrototyped`
const PROTOTYPED: u64 = 256;
/// `DW_OP_bit_piece`
const BIT_PIECE: u64 = 0x9d;

/// The description of a type or of a variable, and the bits that its scalars have together.
pub type Described = (MdId, u32);

#[derive(Default)]
pub struct Told {
    files: Map<Text, MdId>,
    /// The scope of places in a file.
    scopes: Map<MdId, MdId>,
    program: Option<MdId>,
    /// The place that was asked for last, because neighbours usually have the same.
    last: Option<(Loc, Option<ll::Loc>)>,
    types: Map<TypeId, Option<Described>>,
    /// Names that values have. Two values cannot have the same.
    taken: Set<Text>,
}

impl Told {
    /// Forgets what holds only inside of one function.
    pub fn leave_function(&mut self) {
        *self = Told {
            files: core::mem::take(&mut self.files),
            types: core::mem::take(&mut self.types),
            ..Told::default()
        };
    }
}

/// A reference in a field that can be empty.
fn some(id: MdId) -> u64 {
    u64::from(id.0) + 1
}

impl Emitter<'_> {
    fn describe(&mut self, code: u32, fields: &[u64]) -> MdId {
        self.out.add_md(Md::Debug {
            code,
            fields: fields.into(),
        })
    }
    fn text_of(&mut self, s: &str) -> u64 {
        match s {
            "" => 0,
            s => some(self.out.md_text(s)),
        }
    }

    // Places.

    fn file(&mut self, path: &str, text: &str) -> MdId {
        if let Some(&id) = self.told.files.get(path) {
            return id;
        }
        let name = self.text_of(path);
        let id = self.describe(debug::FILE, &[0, name, 0]);
        self.told.files.insert(path.into(), id);
        let pair = [path, text].map(|t| Some(self.out.md_text(t)));
        let node = self.out.md_node(pair.into());
        self.out.add_named("dx.source.contents", node);
        id
    }
    /// The first file, which is the one that the host gave.
    fn main_file(&mut self) -> MdId {
        let sources = self.options.lines;
        let first = sources.and_then(|s| {
            let id = s.ids().find(|&id| !s.get(id).path.is_empty())?;
            Some(s.get(id))
        });
        let (path, text) = first.map_or(("", ""), |s| (&*s.path, &*s.text));
        self.file(path, text)
    }
    /// The file, the line and the column that the user sees.
    fn shown(&mut self, loc: Loc) -> Option<(MdId, u32, u32)> {
        let sources = self.options.lines?;
        let place = sources.place(sources.visible(Span::at(loc, 1)).start)?;
        let source = sources.get(place.source);
        let (path, line) = sources.shown(&place);
        // The text of a file whose lines `#line` gives to another file is not the text of that file.
        let text = if *path == *source.path {
            &source.text
        } else {
            ""
        };
        Some((self.file(path, text), line, sources.character(&place)))
    }
    /// The description of the function.
    pub fn program(&mut self) -> MdId {
        if let Some(id) = self.told.program {
            return id;
        }
        let main = self.main_file();
        let start = self.func.span.start;
        let (file, line, _) = self.shown(start).unwrap_or((main, 0, 0));
        let types = self.out.md_node(list![None]);
        let ty = self.describe(debug::SUBROUTINE_TYPE, &[0, 0, some(types)]);
        let name = match self.is_fold() {
            true => self.names.get(self.func.name),
            false => self.name,
        };
        let name = self.text_of(name);
        let mut fields = [0; 19];
        fields[1] = some(file);
        fields[2] = name;
        fields[4] = some(file);
        fields[5] = line.into();
        fields[6] = some(ty);
        // It is a definition.
        fields[8] = 1;
        fields[9] = line.into();
        fields[13] = PROTOTYPED;
        let id = self.describe(debug::SUBPROGRAM, &fields);
        self.told.program = Some(id);
        self.told.scopes.insert(file, id);
        id
    }
    pub fn place_of(&mut self, loc: Loc) -> Option<ll::Loc> {
        if self.options.lines.is_none() || loc.is_unknown() {
            return None;
        }
        if let Some((l, place)) = self.told.last
            && l == loc
        {
            return place;
        }
        let place = self.shown(loc).map(|(file, line, column)| {
            let program = self.program();
            let scope = match self.told.scopes.get(&file) {
                Some(&s) => s,
                None => {
                    let fields = [0, some(program), some(file), 0];
                    let s = self.describe(debug::LEXICAL_BLOCK_FILE, &fields);
                    self.told.scopes.insert(file, s);
                    s
                }
            };
            ll::Loc {
                line,
                column,
                scope: Some(scope),
                inlined_at: None,
            }
        });
        self.told.last = Some((loc, place));
        place
    }

    // Variables.

    /// Gives an instruction the name of a variable, with a number behind it if the name is taken.
    pub fn name_value(&mut self, v: Value, name: Text) {
        if !matches!(v, Value::Inst(_)) || self.build.f.names.contains_key(&v) || name.is_empty() {
            return;
        }
        let mut whole = name.clone();
        let mut n = 0;
        while !self.told.taken.insert(whole.clone()) {
            n += 1;
            whole = text!("{name}.{n}");
        }
        self.build.f.names.insert(v, whole);
    }
    /// Notes what the source calls values that have just been made.
    pub fn introduce(&mut self, values: Range<ValueId>) {
        if !self.options.lines.is_none() {
            values.iter().for_each(|v| self.introduce_value(v));
        }
    }
    fn introduce_value(&mut self, v: ValueId) {
        let Some(&name) = self.b.names.get(&v) else {
            return;
        };
        if let Some(Known::Leaves(_)) = self.known.get(&v) {
            let leaves = self.leaves(Val::value(v));
            let base = self.name_of(name);
            for (n, &leaf) in leaves.iter().enumerate() {
                let name = match leaves.len() {
                    1 => base.clone(),
                    _ => text!("{base}.i{n}"),
                };
                self.name_value(leaf, name);
            }
        }
    }
    /// Describes the variable that `i` makes or stands for, and how many bits its scalars have.
    ///
    /// Equal descriptions are one, so a function that stands in several places has its variables once.
    fn described_variable(&mut self, i: &Inst, ty: TypeId) -> Option<Described> {
        const LOCAL: u64 = 0x100;
        self.options.lines?;
        let (ty, bits) = self.described(ty)?;
        let program = self.program();
        let main = self.main_file();
        let (file, line, _) = self.shown(i.loc).unwrap_or((main, 0, 0));
        let name = self.text_of(self.names.get(Name(i.data)));
        let fields = [
            0,
            LOCAL,
            some(program),
            name,
            some(file),
            line.into(),
            some(ty),
            0,
            0,
        ];
        Some((self.describe(debug::LOCAL_VARIABLE, &fields), bits))
    }
    /// Takes note of a variable that `tell` names.
    pub fn note_variable(&mut self, i: &Inst) {
        let Some(v) = i.results.first() else { return };
        let described = self.described_variable(i, self.b.values[v]);
        self.known.insert(v, Known::Variable(described));
    }
    /// Says where a variable lies that is memory as a whole.
    pub fn declare_variable(&mut self, i: &Inst) {
        let Some(v) = i.results.first().filter(|_| i.flags & flags::SHOWN != 0) else {
            return;
        };
        let ty = self.target_of(Val::value(v));
        if let Some(described) = self.described_variable(i, ty) {
            self.tell_memory(described, 0, Val::value(v));
        }
    }
    /// Says what a variable, or the part of it to which constants lead, is from now on, or where it lies.
    pub fn tell(&mut self, args: &[Val]) {
        let Some(&Known::Variable(Some(described))) = self.known(args[0]) else {
            return;
        };
        let Some(way) = args[2..].iter().map(|&a| self.step_of(a)).collect() else {
            return;
        };
        let whole = args[0].as_value().map_or(TypeId(0), |v| self.b.values[v]);
        let Some(start) = self.first_bit(whole, way) else {
            return;
        };
        if let Some(v) = args[1].as_value()
            && matches!(self.m.ty(self.b.values[v]), Type::Ptr { .. })
        {
            self.tell_memory(described, start, args[1]);
            return;
        }
        let zero = self.out.int_const(64, 0);
        let (variable, bits) = described;
        let mut at = start;
        for leaf in self.leaves(args[1]) {
            let Some(t) = self.out.type_in(&self.build.f, leaf) else {
                return;
            };
            let size = width(self.out.ty(t));
            self.note("llvm.dbg.value", &[leaf, zero], variable, (at, size), bits);
            at += size;
        }
    }
    fn tell_memory(&mut self, (variable, bits): Described, start: u32, v: Val) {
        // Where a variable is a part of another one, a debugger shows only the other one.
        let is_plain = self.is_plain(self.target_of(v));
        let Some(parts) = self.whole_memory(v).filter(|_| is_plain) else {
            return;
        };
        let mut at = start;
        for p in parts {
            let t = self.cell_type(p.cell);
            let size = width(self.out.ty(t)) * p.len;
            if matches!(p.ptr, Value::Inst(_)) {
                self.note("llvm.dbg.declare", &[p.ptr], variable, (at, size), bits);
            }
            at += size;
        }
    }
    /// The number of a field, an element or a row, which is a constant.
    fn step_of(&mut self, v: Val) -> Option<u32> {
        let leaf = *self.leaves(v).first()?;
        self.out.as_int(leaf).map(|n| n as u32)
    }
    /// Where a part of a type begins if its scalars follow each other.
    fn first_bit(&mut self, t: TypeId, way: List<u32>) -> Option<u32> {
        let mut at = 0;
        let mut ty = self.m.ty(t);
        for k in way {
            ty = match ty {
                Type::Struct(s) => {
                    let fields = &self.m.structs[s].fields;
                    for f in fields.iter().take(k as usize) {
                        at += self.described(f.ty)?.1;
                    }
                    self.m.ty(fields.get(k as usize)?.ty)
                }
                Type::Array { elem, .. } => {
                    at += k * self.described(elem)?.1;
                    self.m.ty(elem)
                }
                Type::Matrix { scalar, cols, .. } => {
                    at += k * cols as u32 * self.basic(scalar).1;
                    Type::Vector(scalar, cols)
                }
                Type::Vector(s, _) => {
                    at += k * self.basic(s).1;
                    Type::Scalar(s)
                }
                _ => return None,
            };
        }
        Some(at)
    }
    /// Whether the scalars of a variable lie in memory in the order in which the type lists them.
    fn is_plain(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            Type::Array { elem, .. } => {
                let mut elem = elem;
                while let Type::Array { elem: next, .. } = self.m.ty(elem) {
                    elem = next;
                }
                !matches!(self.m.ty(elem), Type::Struct(_))
            }
            Type::Struct(s) => self.m.structs[s].fields.iter().all(|f| self.is_plain(f.ty)),
            _ => true,
        }
    }
    /// Calls a function that only tells something about a variable. `piece` are the first bit and the number of bits.
    fn note(
        &mut self,
        function: &str,
        args: &[Value],
        variable: MdId,
        piece: (u32, u32),
        bits: u32,
    ) {
        let expression = match piece {
            (0, n) if n == bits => self.describe(debug::EXPRESSION, &[0]),
            (at, n) => self.describe(debug::EXPRESSION, &[0, BIT_PIECE, at.into(), n.into()]),
        };
        let Some(ty) = self.out.type_in(&self.build.f, args[0]) else {
            return;
        };
        let what = match args[0] {
            // These have a number only inside of the function.
            Value::Inst(_) | Value::Arg(_) => {
                self.build.f.local.push((ty, args[0]));
                Value::Local(self.build.f.local.len() as u32 - 1)
            }
            v => Value::Md(self.out.md_value(ty, v)),
        };
        let mut all = list![what];
        all.extend_from_slice(&args[1..]);
        all.extend([Value::Md(variable), Value::Md(expression)]);
        let callee = self.note_function(function, args.len() == 2);
        let i = self.raw(ll::Op::Call(callee), self.t.void, &all, 0);
        if self.build.f.insts[i].loc.is_none() {
            // Even a note that belongs to no line has to say in which function it is.
            self.build.f.insts[i].loc = Some(ll::Loc {
                line: 0,
                column: 0,
                scope: Some(self.program()),
                inlined_at: None,
            });
        }
    }
    fn note_function(&mut self, name: &str, has_offset: bool) -> FnId {
        let is_it = |f: (FnId, &ll::Function)| (f.1.name.as_str() == name).then_some(f.0);
        if let Some(id) = self.out.funcs.iter().find_map(is_it) {
            return id;
        }
        let md = self.out.add_type(Ty::Metadata);
        let mut params = list![md];
        if has_offset {
            params.push(self.t.long);
        }
        params.extend([md, md]);
        let attributes = [ll::attribute::NO_UNWIND, ll::attribute::READ_NONE];
        let attributes = attributes.map(ll::Attribute::Kind).into();
        self.declare(name.into(), self.t.void, params, attributes)
    }

    // Types.

    /// Describes a type whose scalars follow each other. Types without scalars, such as textures, have no description.
    fn described(&mut self, t: TypeId) -> Option<Described> {
        if let Some(&d) = self.told.types.get(&t) {
            return d;
        }
        let d = self.describe_type(t);
        self.told.types.insert(t, d);
        d
    }
    fn describe_type(&mut self, t: TypeId) -> Option<Described> {
        const CLASS: u64 = 0x02;
        const ARRAY: u64 = 0x01;
        const STRUCTURE: u64 = 0x13;
        Some(match self.m.ty(t) {
            Type::Scalar(s) => self.basic(s),
            Type::Vector(s, n) => {
                let member = |i: u32| ["x", "y", "z", "w"][i as usize % 4].into();
                let of = self.basic(s);
                let members = (0..n as u32).map(|i| (member(i), of)).collect();
                self.composite(CLASS, text!("{}{n}", s.name()), members)
            }
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                let of = self.basic(scalar);
                let places = (1..=rows).flat_map(|r| (1..=cols).map(move |c| (r, c)));
                let members = places.map(|(r, c)| (text!("_{r}{c}"), of)).collect();
                self.composite(CLASS, text!("{}{rows}x{cols}", scalar.name()), members)
            }
            Type::Struct(s) => {
                let mut members = List::new();
                for f in &self.m.structs[s].fields {
                    members.push((self.name_of(f.name), self.described(f.ty)?));
                }
                self.composite(STRUCTURE, self.name_of(self.m.structs[s].name), members)
            }
            Type::Array { elem, len, .. } => {
                let (elem, size) = self.described(elem)?;
                let bits = size.checked_mul(len)?;
                let range = self.describe(debug::SUBRANGE, &[0, len.into(), 0]);
                let ranges = self.out.md_node(list![Some(range)]);
                let mut fields = [0; 16];
                fields[1] = ARRAY;
                fields[6] = some(elem);
                fields[7] = bits.into();
                fields[8] = 32;
                fields[11] = some(ranges);
                (self.describe(debug::COMPOSITE_TYPE, &fields), bits)
            }
            _ => return None,
        })
    }
    fn basic(&mut self, s: Scalar) -> Described {
        const TAG: u64 = 0x24;
        let encoding = match s {
            Scalar::Bool => 2,
            s if s.is_float() => 4,
            s if s.is_signed() => 5,
            _ => 7,
        };
        let t = self.t.scalar(stored(s));
        let bits = width(self.out.ty(t));
        let name = self.text_of(s.name());
        let fields = [0, TAG, name, bits.into(), bits.into(), encoding];
        (self.describe(debug::BASIC_TYPE, &fields), bits)
    }
    fn composite(&mut self, tag: u64, name: Text, members: List<(Text, Described)>) -> Described {
        const MEMBER: u64 = 0x0d;
        let mut at = 0;
        let mut nodes = List::new();
        for (name, (ty, bits)) in members {
            let mut fields = [0; 12];
            fields[1] = MEMBER;
            fields[2] = self.text_of(&name);
            fields[6] = some(ty);
            fields[7] = u64::from(bits);
            fields[8] = 32;
            fields[9] = u64::from(at);
            nodes.push(Some(self.describe(debug::DERIVED_TYPE, &fields)));
            at += bits;
        }
        let nodes = self.out.md_node(nodes);
        let mut fields = [0; 16];
        fields[1] = tag;
        fields[2] = self.text_of(&name);
        fields[7] = at.into();
        fields[8] = 32;
        fields[11] = some(nodes);
        (self.describe(debug::COMPOSITE_TYPE, &fields), at)
    }

    // The end.

    /// Ties everything together, when the functions have their places in the module.
    pub fn finish_debug(&mut self, programs: &[(MdId, FnId)]) {
        for &(program, f) in programs {
            let ptr = self.out.funcs[f].ptr;
            let function = self.out.md_value(ptr, Value::Func(f));
            if let Md::Debug { fields, .. } = &mut self.out.metadata[program] {
                fields[15] = some(function);
            }
        }
        let file = self.main_file();
        let by = self.text_of("slag");
        let programs = programs.iter().map(|p| Some(p.0)).collect();
        let programs = self.out.md_node(programs);
        let none = self.out.md_node(List::new());
        let mut fields = [0; 15];
        // A unit is never the same as another one.
        fields[0] = 1;
        fields[1] = LANGUAGE;
        fields[2] = some(file);
        fields[3] = by;
        fields[8] = 1;
        fields[9] = some(none);
        fields[10] = some(none);
        fields[11] = some(programs);
        fields[12] = some(none);
        let unit = self.describe(debug::COMPILE_UNIT, &fields);
        self.out.add_named("llvm.dbg.cu", unit);
        // The first number says that modules which are joined should have the same one.
        for (name, n) in [
            ("Dwarf Version", DWARF_VERSION),
            ("Debug Info Version", RECORD_VERSION),
        ] {
            let items = list![
                Some(self.out.md_int(32, 2)),
                Some(self.out.md_text(name)),
                Some(self.out.md_int(32, n)),
            ];
            let node = self.out.md_node(items);
            self.out.add_named("llvm.module.flags", node);
        }
        if let Md::Debug { fields, .. } = &self.out.metadata[file]
            && let Some(name) = fields[1].checked_sub(1)
        {
            let node = self.out.md_node(list![Some(MdId(name as u32))]);
            self.out.add_named("dx.source.mainFileName", node);
        }
    }
}

/// The bits of a number.
fn width(t: &Ty) -> u32 {
    match t {
        // A truth value takes a whole register.
        Ty::Int(1) => 32,
        Ty::Int(n) => *n,
        Ty::Half => 16,
        Ty::Double => 64,
        _ => 32,
    }
}

/// Whether the instruction only tells something about the source.
pub fn is_note(f: &ll::Function, i: LlInst, m: &ll::Module) -> bool {
    matches!(f.insts[i].op, ll::Op::Call(callee) if m.funcs[callee].name.starts_with("llvm.dbg."))
}

/// Whether an operand of a note is still there. `used` has the instructions that stay.
pub fn is_left(f: &ll::Function, v: Value, used: &Table<LlInst, bool>) -> bool {
    match v {
        Value::Local(n) => match f.local[n as usize].1 {
            Value::Inst(i) => used[i],
            _ => true,
        },
        _ => true,
    }
}

/// Forgets the names and the values of what is gone, and turns values of notes that have become constants into metadata.
pub fn settle_notes(f: &mut ll::Function, m: &mut ll::Module) {
    let mut notes: List<usize> = List::new();
    let mut left: Set<Value> = Set::new();
    for &i in f.blocks.iter().flat_map(|b| b.1) {
        left.insert(Value::Inst(i));
        if is_note(f, i, m) {
            notes.push(f.insts[i].args.0 as usize);
        }
    }
    let old = core::mem::take(&mut f.local);
    for at in notes {
        let Value::Local(n) = f.args[at] else {
            continue;
        };
        let (ty, v) = old[n as usize];
        f.args[at] = match v {
            Value::Inst(_) | Value::Arg(_) => {
                f.local.push((ty, v));
                Value::Local(f.local.len() as u32 - 1)
            }
            _ => Value::Md(m.md_value(ty, v)),
        };
    }
    for (v, name) in core::mem::take(&mut f.names).iter() {
        if left.contains(v) {
            f.names.insert(*v, name.clone());
        }
    }
}
