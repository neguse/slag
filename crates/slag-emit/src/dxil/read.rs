//! Reads LLVM 3.7 bitcode, from this crate or from another compiler of DXIL.

use super::bits::{Item, Reader};
use super::ir::*;
use super::write::{MAGIC, block};
use slag_base::{List, Text, list};

/// What keeps a module from being read.
pub type Fault = &'static str;

const BROKEN: Fault = "the bitcode is damaged";
const UNKNOWN: Fault = "the bitcode has a construct that DXIL does not use";

struct State {
    m: Module,
    /// Every value that has a number at this point. A constant that is still to come is `None`.
    values: List<Option<Value>>,
    /// The attribute groups, by number.
    groups: List<(u64, (u32, List<Attribute>))>,
    /// The functions with a body. The bodies come in this order.
    bodies: List<FnId>,
    /// The types by the numbers of the file, because equal types can be there twice.
    types: List<TyId>,
    /// Initial values by their number, which a later block of constants gives.
    inits: List<(VarId, usize)>,
}

fn text(chars: &[u64]) -> Text {
    let bytes: List<u8> = chars.iter().map(|&c| c as u8).collect();
    Text::from_utf8_lossy(&bytes)
}

/// Undoes `signed` of the writer.
fn unsigned(v: u64) -> i64 {
    match v {
        1 => i64::MIN,
        v if v & 1 == 0 => (v >> 1) as i64,
        v => ((v >> 1) as i64).wrapping_neg(),
    }
}

fn field(f: &[u64], i: usize) -> Result<u64, Fault> {
    f.get(i).copied().ok_or(BROKEN)
}

pub fn read(bytes: &[u8]) -> Result<Module, Fault> {
    let magic = bytes.get(..4).ok_or(BROKEN)?;
    if magic != MAGIC.to_le_bytes() {
        return Err("this is not LLVM bitcode");
    }
    let mut r = Reader::new(bytes);
    r.fixed(32);
    let mut s = State {
        m: Module::new(),
        values: List::new(),
        groups: List::new(),
        bodies: List::new(),
        types: List::new(),
        inits: List::new(),
    };
    loop {
        match r.next().ok_or(BROKEN)? {
            Item::Block(block::MODULE) => {
                r.enter(block::MODULE).ok_or(BROKEN)?;
                module(&mut r, &mut s)?;
                return Ok(s.m);
            }
            Item::End => return Err(BROKEN),
            _ => {}
        }
    }
}

fn module(r: &mut Reader<'_>, s: &mut State) -> Result<(), Fault> {
    let mut next_body = 0;
    loop {
        let item = r.next().ok_or(BROKEN)?;
        match item {
            Item::End => break,
            Item::Block(b) => match b {
                block::ATTRIBUTE_GROUPS => attribute_groups(r, s)?,
                block::ATTRIBUTES => attributes(r, s)?,
                block::TYPES => types(r, s)?,
                block::CONSTANTS => constants(r, s)?,
                block::METADATA => metadata(r, s, None)?,
                block::SYMBOLS => symbols(r, s, None)?,
                block::FUNCTION => {
                    let f = *s.bodies.get(next_body).ok_or(BROKEN)?;
                    next_body += 1;
                    function(r, s, f)?;
                }
                _ => {}
            },
            Item::Record(code) => {
                let f = &r.fields;
                match code {
                    1 if field(f, 0)? > 1 => return Err(UNKNOWN),
                    2 => s.m.triple = text(f),
                    3 => s.m.layout = text(f),
                    7 => {
                        let ty = s.ty(field(f, 0)?)?;
                        let explicit = field(f, 1)? & 2 != 0;
                        let (ty, space) = if explicit {
                            (ty, (field(f, 1)? >> 2) as u32)
                        } else if let Ty::Ptr(to, space) = *s.m.ty(ty) {
                            (to, space)
                        } else {
                            return Err(BROKEN);
                        };
                        let ptr = s.m.ptr(ty, space);
                        let init = field(f, 2)?;
                        let id = s.m.vars.push(Var {
                            name: Text::new(),
                            ty,
                            ptr,
                            space,
                            constant: field(f, 1)? & 1 != 0,
                            init: None,
                            linkage: field(f, 3)? as u32,
                            align: field(f, 4)? as u8,
                            unnamed_addr: f.get(8).is_some_and(|&v| v != 0),
                        });
                        if init != 0 {
                            s.inits.push((id, init as usize - 1));
                        }
                        s.values.push(Some(Value::Var(id)));
                    }
                    8 => {
                        let mut ty = s.ty(field(f, 0)?)?;
                        if let Ty::Ptr(to, _) = *s.m.ty(ty) {
                            ty = to;
                        }
                        let ptr = s.m.ptr(ty, 0);
                        let mut func = Function::new(Text::new(), ty, ptr);
                        func.calling = field(f, 1)? as u32;
                        func.linkage = field(f, 3)? as u32;
                        func.attributes = field(f, 4)? as u32;
                        if func.attributes as usize > s.m.attributes.len() {
                            return Err(BROKEN);
                        }
                        func.unnamed_addr = f.get(9).is_some_and(|&v| v != 0);
                        let has_body = field(f, 2)? == 0;
                        let id = s.m.funcs.push(func);
                        if has_body {
                            s.bodies.push(id);
                        }
                        s.values.push(Some(Value::Func(id)));
                    }
                    9 => return Err(UNKNOWN),
                    _ => {}
                }
            }
        }
    }
    for (var, value) in core::mem::take(&mut s.inits) {
        s.m.vars[var].init = Some(s.value(value as u64)?);
    }
    Ok(())
}

impl State {
    fn ty(&self, n: u64) -> Result<TyId, Fault> {
        self.types.get(n as usize).copied().ok_or(BROKEN)
    }
    fn value(&self, n: u64) -> Result<Value, Fault> {
        self.values.get(n as usize).copied().flatten().ok_or(BROKEN)
    }
}

fn attribute_groups(r: &mut Reader<'_>, s: &mut State) -> Result<(), Fault> {
    r.enter(block::ATTRIBUTE_GROUPS).ok_or(BROKEN)?;
    while let Item::Record(code) = r.next().ok_or(BROKEN)? {
        if code != 3 {
            continue;
        }
        let f = &r.fields;
        let mut list = list![];
        let mut i = 2;
        let word = |i: &mut usize| -> Result<Text, Fault> {
            let start = *i;
            let len = f.get(start..).and_then(|f| f.iter().position(|&c| c == 0));
            *i = start + len.ok_or(BROKEN)? + 1;
            Ok(text(&f[start..*i - 1]))
        };
        while i < f.len() {
            let kind = f[i];
            i += 1;
            match kind {
                0 => {
                    list.push(Attribute::Kind(field(f, i)? as u32));
                    i += 1;
                }
                1 => {
                    list.push(Attribute::Number(field(f, i)? as u32, field(f, i + 1)?));
                    i += 2;
                }
                3 => list.push(Attribute::Text(word(&mut i)?, Text::new())),
                4 => {
                    let key = word(&mut i)?;
                    list.push(Attribute::Text(key, word(&mut i)?));
                }
                _ => return Err(BROKEN),
            }
        }
        s.groups.push((field(f, 0)?, (field(f, 1)? as u32, list)));
    }
    Ok(())
}

fn attributes(r: &mut Reader<'_>, s: &mut State) -> Result<(), Fault> {
    r.enter(block::ATTRIBUTES).ok_or(BROKEN)?;
    while let Item::Record(code) = r.next().ok_or(BROKEN)? {
        if code != 2 {
            return Err(UNKNOWN);
        }
        let mut set = list![];
        for id in &r.fields {
            let g = s.groups.iter().find(|(n, _)| n == id).ok_or(BROKEN)?;
            set.push(g.1.clone());
        }
        s.m.attributes.push(set);
    }
    Ok(())
}

fn types(r: &mut Reader<'_>, s: &mut State) -> Result<(), Fault> {
    r.enter(block::TYPES).ok_or(BROKEN)?;
    // A pointer can come before the structure that it points to, so the numbers are only resolved at the end.
    // Within a named structure this is the only way to refer to something later, and DXIL has no recursive types.
    let mut rows: List<(u32, List<u64>, Text)> = list![];
    let mut name = Text::new();
    while let Item::Record(code) = r.next().ok_or(BROKEN)? {
        match code {
            1 => {}
            19 => name = text(&r.fields),
            _ => {
                let named = matches!(code, 6 | 20);
                let name = if named {
                    core::mem::take(&mut name)
                } else {
                    Text::new()
                };
                rows.push((code, r.fields.clone(), name));
            }
        }
    }
    let mut done: List<Option<TyId>> = rows.iter().map(|_| None).collect();
    // Each round finishes the types whose parts are finished. The first round does nearly all.
    let mut left = rows.len();
    while left > 0 {
        let before = left;
        for i in 0..rows.len() {
            if done[i].is_some() {
                continue;
            }
            let (code, f, name) = &rows[i];
            let get = |n: usize| field(f, n);
            let part = |n: u64| done.get(n as usize).copied().ok_or(BROKEN);
            let parts = |from: usize| -> Result<Option<List<TyId>>, Fault> {
                f.get(from..)
                    .ok_or(BROKEN)?
                    .iter()
                    .map(|&n| part(n))
                    .collect()
            };
            let ty = match code {
                2 => Ty::Void,
                3 => Ty::Float,
                4 => Ty::Double,
                5 => Ty::Label,
                6 => Ty::Opaque(name.clone()),
                7 => Ty::Int(get(0)? as u32),
                8 => match part(get(0)?)? {
                    Some(t) => Ty::Ptr(t, f.get(1).map_or(0, |&n| n as u32)),
                    None => continue,
                },
                10 => Ty::Half,
                11 => match part(get(1)?)? {
                    Some(t) => Ty::Array(get(0)?, t),
                    None => continue,
                },
                12 => match part(get(1)?)? {
                    Some(t) => Ty::Vector(get(0)? as u32, t),
                    None => continue,
                },
                16 => Ty::Metadata,
                18 | 20 => match parts(1)? {
                    Some(fields) => Ty::Struct {
                        name: name.clone(),
                        fields,
                        packed: get(0)? != 0,
                    },
                    None => continue,
                },
                21 => match parts(1)? {
                    Some(mut params) if !params.is_empty() => {
                        let ret = params.remove(0);
                        Ty::Func {
                            ret,
                            params,
                            varargs: get(0)? != 0,
                        }
                    }
                    Some(_) => return Err(BROKEN),
                    None => continue,
                },
                _ => return Err(UNKNOWN),
            };
            done[i] = Some(s.m.add_type(ty));
            left -= 1;
        }
        if left == before {
            return Err(UNKNOWN);
        }
    }
    s.types = done.into_iter().flatten().collect();
    Ok(())
}

/// Reads a block of constants and appends them to the values.
fn constants(r: &mut Reader<'_>, s: &mut State) -> Result<(), Fault> {
    r.enter(block::CONSTANTS).ok_or(BROKEN)?;
    let first = s.values.len();
    let mut rows: List<(u32, TyId, List<u64>)> = list![];
    let mut ty = None;
    while let Item::Record(code) = r.next().ok_or(BROKEN)? {
        if code == 1 {
            ty = Some(s.ty(field(&r.fields, 0)?)?);
        } else {
            rows.push((code, ty.ok_or(BROKEN)?, r.fields.clone()));
            s.values.push(None);
        }
    }
    let mut left = rows.len();
    while left > 0 {
        let before = left;
        for (i, (code, ty, f)) in rows.iter().enumerate() {
            if s.values[first + i].is_none()
                && let Some(c) = constant(s, *code, *ty, f)?
            {
                let v = s.m.add_const(c);
                s.values[first + i] = Some(v);
                left -= 1;
            }
        }
        if left == before {
            return Err(BROKEN);
        }
    }
    Ok(())
}

/// One constant, or nothing while it waits for another.
fn constant(s: &mut State, code: u32, ty: TyId, f: &[u64]) -> Result<Option<Const>, Fault> {
    let known = |n: u64| s.values.get(n as usize).copied().ok_or(BROKEN);
    // Zero has one form, so equal constants are equal.
    let number = |t: TyId, bits: u64, m: &Module| match m.ty(t) {
        Ty::Int(w) if *w <= 64 => {
            let bits = if *w == 64 {
                bits
            } else {
                bits & ((1 << w) - 1)
            };
            Ok(if bits == 0 {
                Const::Null(t)
            } else {
                Const::Int(t, bits)
            })
        }
        Ty::Half | Ty::Float | Ty::Double => Ok(if bits == 0 {
            Const::Null(t)
        } else {
            Const::Float(t, bits)
        }),
        _ => Err(UNKNOWN),
    };
    Ok(Some(match code {
        2 => Const::Null(ty),
        3 => Const::Undef(ty),
        4 => number(ty, unsigned(field(f, 0)?) as u64, &s.m)?,
        6 => number(ty, field(f, 0)?, &s.m)?,
        7 => {
            let items: Result<Option<List<Value>>, Fault> = f.iter().map(|&n| known(n)).collect();
            match items? {
                Some(items) => Const::Aggregate(ty, items),
                None => return Ok(None),
            }
        }
        22 | 8 | 9 => {
            let elem = match *s.m.ty(ty) {
                Ty::Array(_, t) | Ty::Vector(_, t) => t,
                _ => return Err(BROKEN),
            };
            let mut items = List::with_capacity(f.len());
            for &n in f {
                let c = number(elem, n, &s.m)?;
                items.push(s.m.add_const(c));
            }
            if code == 9 {
                items.push(s.m.add_const(Const::Null(elem)));
            }
            Const::Aggregate(ty, items)
        }
        11 => match known(field(f, 2)?)? {
            Some(v) => Const::Cast(ty, Cast::from_code(field(f, 0)?).ok_or(BROKEN)?, v),
            None => return Ok(None),
        },
        12 | 20 => {
            let odd = f.len() % 2;
            let mut args = list![];
            for pair in f[odd..].as_chunks::<2>().0 {
                match known(pair[1])? {
                    Some(v) => args.push(v),
                    None => return Ok(None),
                }
            }
            let source = if odd == 1 {
                s.ty(f[0])?
            } else {
                match *s.m.ty(s.ty(field(f, 0)?)?) {
                    Ty::Ptr(to, _) => to,
                    _ => return Err(BROKEN),
                }
            };
            Const::Gep {
                ty,
                source,
                inbounds: code == 20,
                args,
            }
        }
        _ => return Err(UNKNOWN),
    }))
}

/// Reads the metadata of the module, or that of a function, which only names values.
fn metadata(
    r: &mut Reader<'_>,
    s: &mut State,
    f: Option<(&mut Function, usize)>,
) -> Result<(), Fault> {
    r.enter(block::METADATA).ok_or(BROKEN)?;
    let mut name = Text::new();
    let mut local = f;
    while let Item::Record(code) = r.next().ok_or(BROKEN)? {
        let f = &r.fields;
        let md = match code {
            1 => Md::Text(text(f)),
            2 => {
                let ty = s.ty(field(f, 0)?)?;
                let n = field(f, 1)?;
                if let Some((func, outside)) = &mut local {
                    // The block comes before the instructions that it speaks of.
                    let v = match s.values.get(n as usize) {
                        Some(v) => v.ok_or(BROKEN)?,
                        None => later(n, *outside)?,
                    };
                    func.local.push((ty, v));
                    continue;
                }
                Md::Value(ty, s.value(n)?)
            }
            3 | 5 => {
                let node = |&n: &u64| (n != 0).then(|| MdId(n as u32 - 1));
                Md::Node {
                    distinct: code == 5,
                    items: f.iter().map(node).collect(),
                }
            }
            4 => {
                name = text(f);
                continue;
            }
            6 => {
                let id = field(f, 0)? as usize;
                if id > 1 << 16 {
                    return Err(BROKEN);
                }
                while s.m.kinds.len() <= id {
                    s.m.kinds.push(Text::new());
                }
                s.m.kinds[id] = text(&f[1..]);
                continue;
            }
            10 => {
                let nodes = f.iter().map(|&n| MdId(n as u32)).collect();
                s.m.named.push((core::mem::take(&mut name), nodes));
                continue;
            }
            7 | 12..=30 => Md::Debug {
                code,
                fields: f.clone(),
            },
            _ => return Err(UNKNOWN),
        };
        if local.is_some() {
            return Err(UNKNOWN);
        }
        // The numbers in the file are those of the table, so nothing may be merged here.
        s.m.metadata.push(md);
    }
    Ok(())
}

fn symbols(r: &mut Reader<'_>, s: &mut State, f: Option<&mut Function>) -> Result<(), Fault> {
    r.enter(block::SYMBOLS).ok_or(BROKEN)?;
    let mut f = f;
    while let Item::Record(code) = r.next().ok_or(BROKEN)? {
        let id = field(&r.fields, 0)?;
        let name = text(&r.fields[1..]);
        let v = if code == 2 {
            Value::Block(BlockId(id as u32))
        } else {
            s.value(id)?
        };
        match (v, &mut f) {
            (Value::Var(g), None) => s.m.vars[g].name = name,
            (Value::Func(g), None) => s.m.funcs[g].name = name,
            (v, Some(f)) => {
                f.names.insert(v, name);
            }
            _ => return Err(BROKEN),
        }
    }
    Ok(())
}

fn function(r: &mut Reader<'_>, s: &mut State, id: FnId) -> Result<(), Fault> {
    r.enter(block::FUNCTION).ok_or(BROKEN)?;
    let outside = s.values.len();
    let empty = Function::new(Text::new(), s.m.funcs[id].ty, s.m.funcs[id].ptr);
    let mut f = core::mem::replace(&mut s.m.funcs[id], empty);
    let Ty::Func { params, .. } = s.m.ty(f.ty) else {
        return Err(BROKEN);
    };
    let params = params.len() as u32;
    s.values.extend((0..params).map(|i| Some(Value::Arg(i))));
    let mut order: List<InstId> = list![];
    let mut blocks = 0;
    let mut current = BlockId(0);
    let mut loc: Option<Loc> = None;
    loop {
        match r.next().ok_or(BROKEN)? {
            Item::End => break,
            Item::Block(b) => match b {
                block::CONSTANTS => constants(r, s)?,
                block::METADATA => metadata(r, s, Some((&mut f, outside)))?,
                block::SYMBOLS => symbols(r, s, Some(&mut f))?,
                block::ATTACHED => {
                    r.enter(b).ok_or(BROKEN)?;
                    while let Item::Record(code) = r.next().ok_or(BROKEN)? {
                        if code != 11 {
                            continue;
                        }
                        let own = r.fields.len().is_multiple_of(2);
                        for p in r.fields[usize::from(!own)..].as_chunks::<2>().0 {
                            let (kind, node) = (p[0] as u32, MdId(p[1] as u32));
                            if own {
                                f.own.push((kind, node));
                            } else {
                                let i = *order.get(r.fields[0] as usize).ok_or(BROKEN)?;
                                f.attached.push((i, kind, node));
                            }
                        }
                    }
                }
                _ => {}
            },
            Item::Record(1) => {
                blocks = field(&r.fields, 0)? as usize;
                // Every block has at least one instruction, which takes more than a byte.
                if blocks > r.len() {
                    return Err(BROKEN);
                }
                f.blocks.resize(blocks, List::new());
            }
            Item::Record(33) => {
                let &last = order.last().ok_or(BROKEN)?;
                f.insts[last].loc = loc;
            }
            Item::Record(35) => {
                let v = &r.fields;
                let node = |n: u64| (n != 0).then(|| MdId(n as u32 - 1));
                loc = Some(Loc {
                    line: field(v, 0)? as u32,
                    column: field(v, 1)? as u32,
                    scope: node(field(v, 2)?),
                    inlined_at: node(field(v, 3)?),
                });
                let &last = order.last().ok_or(BROKEN)?;
                f.insts[last].loc = loc;
            }
            Item::Record(code) => {
                let inst = instruction(s, &mut f, code, &r.fields, blocks, outside)?;
                let ends = matches!(inst.op, Op::Br | Op::Switch | Op::Ret | Op::Unreachable);
                let gives = *s.m.ty(inst.ty) != Ty::Void;
                let i = f.insts.push(inst);
                order.push(i);
                f.blocks.get_mut(current).ok_or(BROKEN)?.push(i);
                if gives {
                    s.values.push(Some(Value::Inst(i)));
                }
                if ends {
                    current.0 += 1;
                }
            }
        }
    }
    // References to later values were left as their number and now have an instruction.
    for a in f
        .args
        .iter_mut()
        .chain(f.local.iter_mut().map(|l| &mut l.1))
    {
        if let Value::Inst(InstId(n)) = *a
            && n >= LATER
        {
            *a = s.value(outside as u64 + u64::from(n - LATER))?;
        }
    }
    s.values.truncate(outside);
    s.m.funcs[id] = f;
    Ok(())
}

/// Instructions with numbers from here on stand for values that are still to come, counted from the function's first.
const LATER: u32 = 1 << 31;

fn later(n: u64, outside: usize) -> Result<Value, Fault> {
    let n = n
        .checked_sub(outside as u64)
        .and_then(|n| u32::try_from(n).ok());
    Ok(Value::Inst(InstId(
        LATER + n.filter(|n| *n < LATER).ok_or(BROKEN)?,
    )))
}

/// Goes through the fields of one instruction.
struct Fields<'a> {
    f: &'a [u64],
    at: usize,
    /// The number of the value that the instruction gives.
    now: usize,
    /// How many values the module has. Those of the function follow them.
    outside: usize,
}

impl Fields<'_> {
    fn next(&mut self) -> Result<u64, Fault> {
        self.at += 1;
        field(self.f, self.at - 1)
    }
    fn opt(&mut self) -> u64 {
        self.at += 1;
        self.f.get(self.at - 1).copied().unwrap_or(0)
    }
    fn at(&self, s: &State, n: i64) -> Result<Value, Fault> {
        let id = (self.now as i64).checked_sub(n).ok_or(BROKEN)?;
        match s.values.get(usize::try_from(id).map_err(|_| BROKEN)?) {
            Some(v) => v.ok_or(BROKEN),
            None => {
                let later = id as u64 - self.outside as u64;
                let later = u32::try_from(later)
                    .ok()
                    .filter(|n| *n < LATER)
                    .ok_or(BROKEN)?;
                Ok(Value::Inst(InstId(LATER + later)))
            }
        }
    }
    /// An operand whose type follows from the others.
    fn value(&mut self, s: &State) -> Result<Value, Fault> {
        let n = self.next()?;
        self.at(s, i64::from(n as u32 as i32))
    }
    /// An operand that names its type if it is still to come.
    fn typed(&mut self, s: &State) -> Result<(Value, Option<TyId>), Fault> {
        let v = self.value(s)?;
        let ty = match v {
            Value::Inst(InstId(n)) if n >= LATER => Some(s.ty(self.next()?)?),
            _ => None,
        };
        Ok((v, ty))
    }
    fn block(&mut self, blocks: usize) -> Result<Value, Fault> {
        let n = self.next()? as usize;
        if n < blocks {
            Ok(Value::Block(BlockId(n as u32)))
        } else {
            Err(BROKEN)
        }
    }
}

fn instruction(
    s: &mut State,
    f: &mut Function,
    code: u32,
    fields: &[u64],
    blocks: usize,
    outside: usize,
) -> Result<Inst, Fault> {
    let now = s.values.len();
    let mut r = Fields {
        f: fields,
        at: 0,
        now,
        outside,
    };
    let start = f.args.len() as u32;
    let void = s.m.add_type(Ty::Void);
    let mut inst = Inst {
        op: Op::Unreachable,
        ty: void,
        args: (start, 0),
        flags: 0,
        align: 0,
        inner: None,
        loc: None,
    };
    let type_of = |s: &State, f: &Function, v: (Value, Option<TyId>)| {
        v.1.or_else(|| s.m.type_in(f, v.0)).ok_or(BROKEN)
    };
    let mut args: List<Value> = list![];
    match code {
        2 => {
            let a = r.typed(s)?;
            args.extend([a.0, r.value(s)?]);
            inst.ty = type_of(s, f, a)?;
            inst.op = Op::Binary(Binary::from_code(r.next()?).ok_or(BROKEN)?);
            inst.flags = r.opt() as u8;
        }
        3 => {
            args.push(r.typed(s)?.0);
            inst.ty = s.ty(r.next()?)?;
            inst.op = Op::Cast(Cast::from_code(r.next()?).ok_or(BROKEN)?);
        }
        28 | 9 => {
            let a = r.typed(s)?;
            args.extend([a.0, r.value(s)?]);
            let bit = s.m.int(1);
            let of = type_of(s, f, a)?;
            inst.ty = match *s.m.ty(of) {
                Ty::Vector(n, _) => s.m.add_type(Ty::Vector(n, bit)),
                _ => bit,
            };
            inst.op = Op::Cmp(Pred::from_code(r.next()?).ok_or(BROKEN)?);
            inst.flags = r.opt() as u8;
        }
        29 => {
            let yes = r.typed(s)?;
            let no = r.value(s)?;
            let cond = r.typed(s)?.0;
            args.extend([cond, yes.0, no]);
            inst.ty = type_of(s, f, yes)?;
            inst.op = Op::Select;
        }
        16 => {
            inst.ty = s.ty(r.next()?)?;
            while r.at < fields.len() {
                let back = unsigned(r.next()?);
                args.extend([r.at(s, back)?, r.block(blocks)?]);
            }
            inst.op = Op::Phi;
        }
        19 => {
            let ty = s.ty(r.next()?)?;
            r.next()?;
            args.push(s.value(r.next()?)?);
            let align = r.next()?;
            let inner = match *s.m.ty(ty) {
                _ if align & 1 << 6 != 0 => ty,
                Ty::Ptr(to, _) => to,
                _ => return Err(BROKEN),
            };
            inst.inner = Some(inner);
            inst.ty = s.m.ptr(inner, 0);
            inst.align = align as u8 & 31;
            inst.op = Op::Alloca;
        }
        20 => {
            let p = r.typed(s)?;
            args.push(p.0);
            inst.ty = if fields.len() > r.at + 2 {
                s.ty(r.next()?)?
            } else {
                match *s.m.ty(type_of(s, f, p)?) {
                    Ty::Ptr(to, _) => to,
                    _ => return Err(BROKEN),
                }
            };
            inst.align = r.next()? as u8;
            inst.flags = r.next()? as u8;
            inst.op = Op::Load;
        }
        44 => {
            args.extend([r.typed(s)?.0, r.typed(s)?.0]);
            inst.align = r.next()? as u8;
            inst.flags = r.next()? as u8;
            inst.op = Op::Store;
        }
        43 => {
            inst.flags = r.next()? as u8;
            inst.inner = Some(s.ty(r.next()?)?);
            let base = r.typed(s)?;
            args.push(base.0);
            while r.at < fields.len() {
                args.push(r.typed(s)?.0);
            }
            let Ty::Ptr(_, space) = *s.m.ty(type_of(s, f, base)?) else {
                return Err(BROKEN);
            };
            let mut to = inst.inner.ok_or(BROKEN)?;
            for &a in args.iter().skip(2) {
                to = match s.m.ty(to) {
                    Ty::Array(_, t) | Ty::Vector(_, t) => *t,
                    Ty::Struct { fields, .. } => {
                        let i = s.m.as_int(a).ok_or(BROKEN)? as usize;
                        *fields.get(i).ok_or(BROKEN)?
                    }
                    _ => return Err(BROKEN),
                };
            }
            inst.ty = s.m.ptr(to, space);
            inst.op = Op::Gep;
        }
        26 => {
            let a = r.typed(s)?;
            args.push(a.0);
            let i = r.next()? as u32;
            if r.at != fields.len() {
                return Err(UNKNOWN);
            }
            inst.ty = match s.m.ty(type_of(s, f, a)?) {
                Ty::Struct { fields, .. } => *fields.get(i as usize).ok_or(BROKEN)?,
                Ty::Array(_, t) => *t,
                _ => return Err(BROKEN),
            };
            inst.op = Op::ExtractValue(i);
        }
        6 => {
            let a = r.typed(s)?;
            args.extend([a.0, r.typed(s)?.0]);
            inst.ty = match *s.m.ty(type_of(s, f, a)?) {
                Ty::Vector(_, t) => t,
                _ => return Err(BROKEN),
            };
            inst.op = Op::ExtractElement;
        }
        7 => {
            let a = r.typed(s)?;
            args.extend([a.0, r.value(s)?, r.typed(s)?.0]);
            inst.ty = type_of(s, f, a)?;
            inst.op = Op::InsertElement;
        }
        8 => {
            let a = r.typed(s)?;
            let b = r.value(s)?;
            let mask = r.typed(s)?;
            args.extend([a.0, b, mask.0]);
            let (Ty::Vector(_, elem), Ty::Vector(n, _)) =
                (s.m.ty(type_of(s, f, a)?), s.m.ty(type_of(s, f, mask)?))
            else {
                return Err(BROKEN);
            };
            let ty = Ty::Vector(*n, *elem);
            inst.ty = s.m.add_type(ty);
            inst.op = Op::ShuffleVector;
        }
        34 => {
            r.next()?;
            let cc = r.next()?;
            if cc & 1 << 15 != 0 {
                r.next()?;
            }
            let Value::Func(callee) = r.typed(s)?.0 else {
                return Err(UNKNOWN);
            };
            inst.flags = cc as u8 & 1;
            let ty = if callee.0 as usize >= s.m.funcs.len() {
                return Err(BROKEN);
            } else {
                s.m.funcs[callee].ty
            };
            let Ty::Func { ret, params, .. } = s.m.ty(ty) else {
                return Err(BROKEN);
            };
            inst.ty = *ret;
            for &p in params {
                if *s.m.ty(p) == Ty::Metadata {
                    let n = r.now as u32;
                    let id = n.wrapping_sub(r.next()? as u32);
                    let all = s.m.metadata.len() as u32;
                    args.push(match id.checked_sub(all) {
                        None => Value::Md(MdId(id)),
                        Some(i) if (i as usize) < f.local.len() => Value::Local(i),
                        Some(_) => return Err(BROKEN),
                    });
                } else {
                    args.push(r.value(s)?);
                }
            }
            inst.op = Op::Call(callee);
        }
        38 => {
            args.extend([r.typed(s)?.0, r.value(s)?]);
            inst.ty = s.m.type_in(f, args[1]).ok_or(BROKEN)?;
            inst.op = Op::Rmw(Rmw::from_code(r.next()?).ok_or(BROKEN)?);
            inst.flags = r.next()? as u8;
        }
        46 => {
            args.push(r.typed(s)?.0);
            let old = r.typed(s)?;
            args.extend([old.0, r.value(s)?]);
            let bit = s.m.int(1);
            let fields = list![type_of(s, f, old)?, bit];
            inst.ty = s.m.add_type(Ty::Struct {
                name: Text::new(),
                fields,
                packed: false,
            });
            inst.flags = r.next()? as u8;
            inst.op = Op::CmpXchg;
        }
        11 => {
            args.push(r.block(blocks)?);
            if fields.len() == 3 {
                args.push(r.block(blocks)?);
                args.push(r.value(s)?);
            }
            inst.op = Op::Br;
        }
        12 => {
            r.next()?;
            args.push(r.value(s)?);
            args.push(r.block(blocks)?);
            while r.at < fields.len() {
                let v = s.value(r.next()?)?;
                args.extend([v, r.block(blocks)?]);
            }
            inst.op = Op::Switch;
        }
        10 => {
            if !fields.is_empty() {
                args.push(r.typed(s)?.0);
            }
            inst.op = Op::Ret;
        }
        15 => {}
        _ => return Err(UNKNOWN),
    }
    inst.args.1 = args.len() as u32;
    f.args.append(&mut args);
    Ok(inst)
}
