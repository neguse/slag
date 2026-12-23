//! Argument buffers of Metal.
//!
//! There a `ParameterBlock` is a struct in a buffer, whose members are numbers, resources and pointers to other such structs.
//! The IR has one global for the numbers and one for each resource. Here they become members of one struct again.

use super::Emitter;
use super::expr::{Expr, Prec};
use super::memory::{Abi, round_up};
use slag_base::{List, Text, text};
use slag_ir::*;

/// The struct that a block points to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    /// The struct of its numbers, which gets the resources as further members.
    Numbers(StructId),
    /// A struct for a block without numbers.
    Own(u32),
}

/// A member of such a struct that the IR does not have there.
#[derive(Clone)]
pub struct Member {
    pub at: u32,
    pub size: u32,
    pub name: Text,
    kind: Kind,
}

#[derive(Clone)]
enum Kind {
    /// The same resource in one or more blocks of this type.
    Resource(TypeId, List<GlobalId>),
    Block(Shape),
}

pub struct Block {
    buffer: u32,
    steps: List<u32>,
    shape: Shape,
    /// The pointer to the struct.
    pointer: Expr,
    /// The first global that is in it, which gives it a place among the parameters.
    pub first: GlobalId,
}

/// Stands in the text of a place for an index that comes later: `block_0->lights_0[$].map_0`.
const HOLE: char = '$';

/// The size of a resource and of a pointer in an argument buffer.
const HANDLE: u32 = 8;

impl Emitter<'_> {
    /// Finds the argument buffers, and the places of all globals in them.
    pub fn find_blocks(&mut self) {
        if self.lang != Lang::Metal {
            return;
        }
        let m = self.m;
        let mut inside = List::new();
        for (g, global) in m.globals.iter() {
            let way = steps(global);
            if let Some((&buffer, rest)) = way.split_first()
                && !rest.is_empty()
            {
                inside.push((buffer, List::from_iter(rest.iter().copied()), g));
            }
        }
        // Outer blocks come first, so that their structs are known when something is put into them.
        inside.sort_by_key(|(buffer, steps, g)| (*buffer, steps.len(), g.0));
        for (buffer, steps, g) in inside {
            self.span = m.globals[g].span;
            if is_numbers(m.ty(m.globals[g].ty)) {
                self.block(buffer, &steps, g);
                continue;
            }
            let (&at, outer) = steps.split_last().expect("a way inside a block has a step");
            let outer = self.block(buffer, outer, g);
            let kind = Kind::Resource(m.globals[g].ty, List::from([g]));
            let (place, _) = self.member(
                outer,
                at,
                &last_word(self.names.get(m.globals[g].name)),
                kind,
            );
            self.globals.insert(g, place);
            self.note_root(g, buffer);
        }
    }
    /// Notes that whoever uses this global needs the outermost block of the buffer, which has to be known already.
    fn note_root(&mut self, g: GlobalId, buffer: u32) {
        let is_root = |b: &Block| b.buffer == buffer && b.steps.is_empty();
        let root = self.blocks.iter().position(is_root);
        let root = root.expect("a block is made after the ones around it");
        self.roots.insert(g, root as u32);
    }

    /// The block at the end of a way, which is made when something is first found in it.
    fn block(&mut self, buffer: u32, way: &[u32], inside: GlobalId) -> usize {
        let known = |b: &Block| b.buffer == buffer && *b.steps == *way;
        if let Some(k) = self.blocks.iter().position(known) {
            return k;
        }
        let m = self.m;
        let numbers = m.globals.iter().find(|(_, g)| {
            let s = steps(g);
            is_numbers(m.ty(g.ty)) && s.first() == Some(&buffer) && s[1..] == *way
        });
        let mut shape = Shape::Own(self.own_structs.len() as u32);
        let hint = match numbers {
            Some((_, g)) => {
                if let Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } =
                    m.ty(g.ty)
                {
                    match m.ty(elem) {
                        Type::Struct(s) => shape = Shape::Numbers(s),
                        _ => self.unsupported("a block whose numbers are not in a struct"),
                    }
                }
                Text::from(self.names.get(g.name))
            }
            None => {
                // The name of a global is the way to it in the source: `block.inner.map`.
                let path = self.names.get(m.globals[inside].name);
                let parts: List<&str> = path.split('.').collect();
                Text::from(parts[way.len().min(parts.len() - 1)])
            }
        };
        let hint = last_word(&hint);
        if shape == Shape::Own(self.own_structs.len() as u32) {
            self.own_structs.push((hint.clone(), None));
        }
        let pointer = match way.split_last() {
            None => Expr::atom(self.namer.fresh(&hint)),
            Some((&at, outer)) => {
                let outer = self.block(buffer, outer, inside);
                let (place, same) = self.member(outer, at, &hint, Kind::Block(shape));
                // Another block of the same type has this one already.
                shape = same.unwrap_or(shape);
                place
            }
        };
        self.blocks.push(Block {
            buffer,
            steps: List::from_iter(way.iter().copied()),
            shape,
            pointer: pointer.clone(),
            first: numbers.map_or(inside, |(g, _)| g.min(inside)),
        });
        if let Some((g, _)) = numbers {
            self.globals.insert(g, pointer);
            self.note_root(g, buffer);
        }
        self.blocks.len() - 1
    }

    /// Puts something into the struct of a block, and gives its place. If a block is there already, it also gives the struct of that one.
    fn member(&mut self, block: usize, at: u32, hint: &str, kind: Kind) -> (Expr, Option<Shape>) {
        let m = self.m;
        let mut shape = self.blocks[block].shape;
        let mut at = at;
        let mut text = text!("{}->", self.blocks[block].pointer.primary());
        let mut ty = match kind {
            Kind::Resource(ty, _) => Some(ty),
            Kind::Block(_) => None,
        };
        // A struct inside the struct may have both numbers and resources.
        while let Shape::Numbers(s) = shape {
            let fields = m.structs[s].fields.iter().enumerate();
            let before = fields.filter_map(|(i, f)| Some((i, f, f.offset.filter(|&o| o <= at)?)));
            let Some((i, f, start)) = before.max_by_key(|&(_, _, o)| o) else {
                break;
            };
            let (mut inner, mut room) = (f.ty, u32::MAX);
            let mut part = self.field_name(s, i as u32);
            while let Type::Array { elem, stride, .. } = m.ty(inner) {
                (inner, room) = (elem, stride);
                part.push('[');
                part.push(HOLE);
                part.push(']');
            }
            let Type::Struct(inner) = m.ty(inner) else {
                break;
            };
            let size = m.structs[inner].memory.map_or(0, |b| b.size);
            if at - start >= if room == u32::MAX { size } else { room } {
                break;
            }
            for _ in 0..part.matches(HOLE).count() {
                match ty.map(|t| m.ty(t)) {
                    Some(Type::Array { elem, .. }) => ty = Some(elem),
                    _ => {
                        self.unsupported("a block in an array of structs in an argument buffer");
                        break;
                    }
                }
            }
            text.push_str(&text!("{part}."));
            (shape, at) = (Shape::Numbers(inner), at - start);
        }
        let size = ty.map_or(HANDLE, |t| self.handles(t));
        let kind = match (kind, ty) {
            (Kind::Resource(_, g), Some(t)) => Kind::Resource(t, g),
            (kind, _) => kind,
        };
        let list = self.members.get_or_insert_with(shape, List::new);
        let mut same = None;
        let k = match list.iter().position(|x| x.at == at) {
            Some(k) => {
                match (&mut list[k].kind, kind) {
                    (Kind::Resource(a, all), Kind::Resource(b, new)) if *a == b => {
                        all.extend(new.iter().copied());
                    }
                    (Kind::Block(a), Kind::Block(b))
                        if *a == b || matches!((*a, b), (Shape::Own(_), Shape::Own(_))) =>
                    {
                        same = Some(*a);
                    }
                    _ => {
                        self.unsupported("two different things at one place of an argument buffer")
                    }
                }
                k
            }
            None => {
                let k = list.partition_point(|x| x.at < at);
                let name = self.namer.fresh(hint);
                list.insert(
                    k,
                    Member {
                        at,
                        size,
                        name,
                        kind,
                    },
                );
                k
            }
        };
        text.push_str(&self.members[&shape][k].name);
        (Expr::new(text, Prec::Postfix), same)
    }
    /// The size of a resource or of an array of them.
    fn handles(&mut self, t: TypeId) -> u32 {
        match self.m.ty(t) {
            Type::Array { elem, len, stride } => {
                let one = self.handles(elem);
                if stride != 0 && stride != one {
                    self.unsupported(
                        "resources in an array of structs without numbers in an argument buffer",
                    );
                }
                one.saturating_mul(len)
            }
            Type::RuntimeArray { .. } => {
                self.unsupported("an array without a length in an argument buffer");
                HANDLE
            }
            _ => HANDLE,
        }
    }

    /// Lets all resources that share a member have the type that all their uses need.
    pub fn share_traits(&mut self) {
        for list in self.members.values() {
            for x in list {
                let Kind::Resource(_, globals) = &x.kind else {
                    continue;
                };
                let all = globals.iter().filter_map(|g| self.traits.get(g));
                let Some(all) = all.copied().reduce(|a, b| a.or(b)) else {
                    continue;
                };
                for &g in globals {
                    self.traits.insert(g, all);
                }
            }
        }
    }

    /// `type name` for the parameter that points to a block.
    pub fn block_param(&mut self, k: u32) -> (Text, Expr) {
        let (shape, pointer) = {
            let b = &self.blocks[k as usize];
            (b.shape, b.pointer.clone())
        };
        let ty = self.shape_struct(shape);
        (text!("{ty} constant* {}", pointer.text), pointer)
    }
    pub fn block_buffer(&self, k: u32) -> u32 {
        self.blocks[k as usize].buffer
    }
    fn shape_struct(&mut self, shape: Shape) -> Text {
        let k = match shape {
            Shape::Numbers(s) => return self.struct_name(s, Abi::Metal),
            Shape::Own(k) => k as usize,
        };
        let (hint, known) = self.own_structs[k].clone();
        if let Some(name) = known {
            return name;
        }
        let name = self.namer.fresh(&text!("{hint}_block"));
        self.own_structs[k].1 = Some(name.clone());
        if !self.enter("argument buffers inside argument buffers") {
            return name;
        }
        let (mut body, mut end) = (Text::new(), 0);
        let members = self.members.get(&shape).cloned().unwrap_or_default();
        self.write_members(&members, &mut end, &mut body);
        self.leave();
        self.decls
            .push_str(&text!("struct {name}\n{{\n{body}}};\n\n"));
        name
    }
    /// Writes members that follow each other after byte `end` of a struct.
    pub fn write_members(&mut self, members: &[Member], end: &mut u32, body: &mut Text) {
        for x in members {
            let natural = round_up(*end, HANDLE);
            if x.at < *end || !x.at.is_multiple_of(HANDLE) {
                self.bad_offset(x.at);
            } else if x.at > natural {
                self.pad(body, *end, x.at);
            }
            let ty = match &x.kind {
                Kind::Resource(t, globals) => self.member_type(*t, globals[0]),
                Kind::Block(shape) => text!("{} constant*", self.shape_struct(*shape)),
            };
            body.push_str(&text!("    {ty} {};\n", x.name));
            *end = x.at.saturating_add(x.size);
        }
    }
    fn member_type(&mut self, t: TypeId, g: GlobalId) -> Text {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => {
                text!("array<{}, int({len})>", self.member_type(elem, g))
            }
            t => self.resource_type(t, Some(g)),
        }
    }
    /// Puts an index into the first place of a text that waits for one.
    pub fn fill_hole(base: &Expr, i: &str) -> Option<Expr> {
        let at = base.text.find(HOLE)?;
        let text = text!("{}{i}{}", &base.text[..at], &base.text[at + 1..]);
        Some(Expr::new(text, base.prec))
    }
}

/// The numbers of the bindings that lead to a global: the buffer, and then an offset for each block.
fn steps(g: &Global) -> List<u32> {
    let mut way: List<(u32, u32)> = g
        .bindings
        .iter()
        .filter(|b| b.class == BindClass::MetalBuffer)
        .map(|b| (b.set, b.index))
        .collect();
    way.sort();
    way.iter().map(|(_, i)| *i).collect()
}
fn is_numbers(t: Type) -> bool {
    matches!(t, Type::ConstantBuffer { .. } | Type::ParameterBlock { .. })
}
fn last_word(path: &str) -> Text {
    path.rsplit('.').next().unwrap_or(path).into()
}
