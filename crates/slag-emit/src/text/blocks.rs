//! Argument buffers of Metal.
//!
//! There a `ParameterBlock` is a struct in a buffer, whose members are numbers, resources and pointers to other such structs.
//! The IR has one global for the numbers and one for each resource. Here they become members of one struct again.
//! An array of structs with resources is an array for each of them, whose elements are further apart than their size.
//! Those with the same distances become an array of structs again, too.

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
    /// An array of structs without numbers.
    Items(Items),
}

#[derive(Clone, Copy)]
struct Items {
    /// The number of the struct. Its members have the places of the first element.
    item: u32,
    len: u32,
    /// The distance between two elements in bytes.
    stride: u32,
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

// Both are letters that no code contains, because the text around them can hold any operator.
/// Stands in the text of a place for an index that comes later, such as that of the lights in `block_0->lights_0[…].map_0`.
pub const HOLE: char = '\u{1}';
/// Stands for the index of an array with one element, which is not written.
const ONLY: char = '\u{2}';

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
            // Nothing else can be in a buffer whose content is no struct, so a pointer to it is a member like a resource.
            if let Some(Type::Struct(_)) = self.numbers_in(g) {
                self.block(buffer, &steps, g);
                continue;
            }
            let (&at, outer) = steps.split_last().expect("a way inside a block has a step");
            let outer = self.block(buffer, outer, g);
            let kind = Kind::Resource(m.globals[g].ty, List::from([g]));
            let (place, _) = self.member(outer, at, &self.words(g), kind);
            self.globals.insert(g, place);
            self.note_root(g, buffer);
        }
    }
    /// What a global with numbers holds.
    fn numbers_in(&self, g: GlobalId) -> Option<Type> {
        match self.m.ty(self.m.globals[g].ty) {
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                Some(self.m.ty(elem))
            }
            _ => None,
        }
    }
    /// The names of the arrays of structs around a resource, the outermost first, and then its own.
    fn words(&self, g: GlobalId) -> List<Text> {
        let mut words = List::new();
        let mut last = "";
        for word in self.names.get(self.m.globals[g].name).split('.') {
            match word {
                "" => words.push(last.into()),
                word => last = word,
            }
        }
        words.push(last.into());
        words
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
        let numbers = m.globals.iter().find(|(g, global)| {
            let s = steps(global);
            self.numbers_in(*g).is_some() && s.first() == Some(&buffer) && s[1..] == *way
        });
        let mut shape = Shape::Own(self.own_structs.len() as u32);
        let hint = match numbers {
            Some((id, g)) => {
                match self.numbers_in(id) {
                    Some(Type::Struct(s)) => shape = Shape::Numbers(s),
                    _ => self.unsupported("a block whose numbers are not in a struct"),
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
                let words = [hint.clone()];
                let (place, same) = self.member(outer, at, &words, Kind::Block(shape));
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
    ///
    /// `words` are the names of the arrays of structs around it and its own.
    fn member(
        &mut self,
        block: usize,
        at: u32,
        words: &[Text],
        kind: Kind,
    ) -> (Expr, Option<Shape>) {
        let m = self.m;
        let (hint, mut arrays) = words.split_last().expect("everything has a name");
        let mut shape = self.blocks[block].shape;
        let mut at = at;
        let mut text = text!("{}->", self.blocks[block].pointer.primary());
        let mut ty = match kind {
            Kind::Resource(ty, _) => Some(ty),
            Kind::Block(_) | Kind::Items(_) => None,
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
                arrays.split_off_first();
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
        while let Some(t) = ty
            && let Type::Array { elem, len, stride } = m.ty(t)
            && self.dense(t).is_none()
        {
            ty = Some(elem);
            let word = arrays.split_off_first().unwrap_or(hint);
            if len == 1 {
                text.push(ONLY);
                continue;
            }
            let (name, item) = self.items(shape, at, len, stride, word);
            text.push_str(&text!("{name}[{HOLE}]."));
            shape = Shape::Own(item);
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
                    (Kind::Resource(a, all), Kind::Resource(b, new))
                        if *a == b || is_sampler(m.ty(*a)) && is_sampler(m.ty(b)) =>
                    {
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
    /// Finds or makes the array of structs whose first element has something at byte `at`. Gives its name and the struct.
    fn items(&mut self, shape: Shape, at: u32, len: u32, stride: u32, word: &str) -> (Text, u32) {
        let list = self.members.get_or_insert_with(shape, List::new);
        for x in list.iter_mut() {
            // Two arrays with more than one element are further apart than one element is long.
            if let Kind::Items(a) = x.kind
                && (a.len, a.stride) == (len, stride)
                && x.at.abs_diff(at) < stride
            {
                x.at = x.at.min(at);
                return (x.name.clone(), a.item);
            }
        }
        let item = self.own_structs.len() as u32;
        self.own_structs.push((word.into(), None));
        let name = self.namer.fresh(word);
        let k = list.partition_point(|x| x.at < at);
        list.insert(
            k,
            Member {
                at,
                size: len.saturating_mul(stride),
                name: name.clone(),
                kind: Kind::Items(Items { item, len, stride }),
            },
        );
        (name, item)
    }
    /// The size of a resource, or of an array of them in which one follows the other.
    fn dense(&self, t: TypeId) -> Option<u32> {
        match self.m.ty(t) {
            Type::Array { elem, len, stride } => {
                let one = self.dense(elem)?;
                (stride == 0 || stride == one).then(|| one.saturating_mul(len))
            }
            Type::LateArray { .. } | Type::RuntimeArray { .. } => None,
            _ => Some(HANDLE),
        }
    }
    fn handles(&mut self, t: TypeId) -> u32 {
        self.dense(t).unwrap_or_else(|| {
            self.unsupported("an array without a length in an argument buffer");
            HANDLE
        })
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
        match shape {
            Shape::Numbers(s) => self.struct_name(s, Abi::Metal),
            Shape::Own(k) => self.own_struct(k, "block", 0, 0),
        }
    }
    /// The struct number `k` of those that the IR does not have. The places of its members count from `start`, and it has at least `size` bytes.
    fn own_struct(&mut self, k: u32, word: &str, start: u32, size: u32) -> Text {
        let (hint, known) = self.own_structs[k as usize].clone();
        if let Some(name) = known {
            return name;
        }
        let name = self.namer.fresh(&text!("{hint}_{word}"));
        self.own_structs[k as usize].1 = Some(name.clone());
        if !self.enter("argument buffers inside argument buffers") {
            return name;
        }
        let (mut body, mut end) = (Text::new(), 0);
        let members = self.members.get(&Shape::Own(k)).cloned();
        self.write_members(&members.unwrap_or_default(), start, &mut end, &mut body);
        if end < size {
            self.pad(&mut body, end, size, Abi::Metal);
        }
        self.leave();
        self.decls
            .push_str(&text!("struct {name}\n{{\n{body}}};\n\n"));
        name
    }
    /// Writes members that follow each other after byte `end` of a struct. Their places count from `start`.
    pub fn write_members(
        &mut self,
        members: &[Member],
        start: u32,
        end: &mut u32,
        body: &mut Text,
    ) {
        for x in members {
            let natural = round_up(*end, HANDLE);
            let mut at = x.at.saturating_sub(start);
            let ty = match &x.kind {
                Kind::Resource(t, globals) => self.member_type(*t, globals[0]),
                Kind::Block(shape) => text!("{} constant*", self.shape_struct(*shape)),
                Kind::Items(a) => {
                    // The shader may not use the first field of the struct, and then nothing says where the array starts.
                    // The earliest place that is possible never makes it longer than it is.
                    let last = self.end_of(a.item).saturating_sub(start);
                    at = natural.max(last.saturating_sub(a.stride));
                    let from = start.saturating_add(at);
                    let item = self.own_struct(a.item, "item", from, a.stride);
                    text!("array<{item}, int({})>", a.len)
                }
            };
            if at < *end || !at.is_multiple_of(HANDLE) {
                self.unsupported(format_args!("a member of a parameter block at offset {at}"));
            } else if at > natural {
                self.pad(body, *end, at, Abi::Metal);
            }
            body.push_str(&text!("    {ty} {};\n", x.name));
            *end = at.saturating_add(x.size);
        }
    }
    /// The byte behind the last thing that the shader uses in the first element of an array of structs.
    fn end_of(&self, item: u32) -> u32 {
        let list = self.members.get(&Shape::Own(item));
        let Some(x) = list.and_then(|list| list.last()) else {
            return 0;
        };
        match x.kind {
            Kind::Items(a) => {
                let others = (a.len - 1).saturating_mul(a.stride);
                self.end_of(a.item).saturating_add(others)
            }
            _ => x.at.saturating_add(x.size),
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
        let at = base.text.find([HOLE, ONLY])?;
        let i = if base.text[at..].starts_with(HOLE) {
            i
        } else {
            ""
        };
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
fn is_sampler(t: Type) -> bool {
    matches!(t, Type::Sampler { .. })
}
fn last_word(path: &str) -> Text {
    path.rsplit('.').next().unwrap_or(path).into()
}
