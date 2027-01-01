//! Values of interface types.
//!
//! Such a value is a struct with the header that upstream's hosts write, the number of the type, and the bits of the value.
//! What depends on the type inside becomes a function that chooses by this number between all types that the value can have.
//!
//! Which types these are is only known when everything else has been copied, because any function can put another type into a box.
//! So a function that chooses gets its body last. It may need more functions, and then everything is done again until nothing is new.

use crate::Expansion;
use crate::bits::{MAX_LEAVES, Order};
use crate::func::{Copying, Replace};
use crate::places::Steps;
use crate::pointers::has_to_stay;
use slag_base::{Code, Diag, List, Map, Name, Set, Severity, Span, text};
use slag_ir::*;
use slag_sema::{GenericsId, Kind, Res, World, flag};

/// How many combinations of types one instruction may choose between.
const MAX_CHOICES: usize = 1024;
/// How many times in a row the functions that choose may bring up something new.
/// A type that makes values of the same type with other arguments would do so forever.
pub(crate) const MAX_ROUNDS: u32 = 128;
/// The bytes for the value when neither the interface nor a type needs more. Hosts write buffers with this size.
const DEFAULT_SIZE: u64 = 16;
/// The bytes before the value.
const HEADER_SIZE: u64 = 16;
/// The source uses a number for a type about which the request says nothing.
const UNSAID: Code = Code::own(806);
/// `sizeof` gives less than a value has.
const TOO_SMALL: Code = Code::own(807);
/// Whether this is the build with the variable `SLAG_UNSET`, whose results differ where a program depends on something that it does not decide.
/// Here this is the order of the types that the request does not number, and what a number gives that no type has.
const IS_OTHER: bool = option_env!("SLAG_UNSET").is_some();

/// Whether an instruction only hands on the values that it gets.
fn hands_on(op: Op) -> bool {
    op.effect() == Effect::Control
        || matches!(
            op,
            Op::Var
                | Op::Load
                | Op::Store
                | Op::FieldPtr
                | Op::ElemPtr
                | Op::Make
                | Op::Splat
                | Op::Field
                | Op::Elem
                | Op::WithField
                | Op::WithElem
                | Op::Select
                | Op::Call
        )
}

/// A type that values of an interface can have.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Member {
    /// The type without proofs, by which it is found.
    key: TermId,
    ty: TermId,
    proof: TermId,
    /// The host may write this type. It keeps its place in the order of the request.
    is_requested: bool,
    /// The number that the request gives.
    asked: Option<u32>,
    /// The number that the header has for this type.
    number: u32,
}

/// What is in the struct for the bits of a value.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Room {
    /// Words for this number of bytes, and a place for each of these resources.
    Bytes(u64, List<TypeId>),
    /// A value of the only type that there is, which has something without bits in it, such as a texture.
    Value(TypeId),
}

#[derive(Clone, Debug)]
struct Box {
    interface: TermId,
    id: StructId,
    /// The struct inside for the bits of the value.
    bits: StructId,
    room: Room,
    /// The size that the source gives.
    fixed: Option<u64>,
    members: List<Member>,
    /// The types whose bits are put into the box with a number that the program computes.
    bare: Map<TermId, ()>,
    /// How many of the exported types have been looked at.
    seen: usize,
    /// The first place where the program asks how large a value is.
    asked: Option<Span>,
}

impl Box {
    /// The types of the values that can be inside.
    fn contents(&self) -> List<TermId> {
        let members = self.members.iter().map(|m| m.ty);
        members.chain(self.bare.keys().copied()).collect()
    }
}

/// The bits of a value whose type depends on that of an opened one, such as an associated type.
#[derive(Clone, Debug)]
struct Bits {
    /// The type with its opened types numbered.
    term: TermId,
    id: StructId,
    room: Room,
}

/// An operand of an instruction that depends on types which are only known at run time.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Input {
    Const(TermId),
    /// The next of the values that the function gets.
    Value(TermId, TypeId),
    /// The result of an earlier instruction of the choice.
    Step(u32),
}

/// One of the instructions of a choice.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Step {
    pub op: Op,
    pub data: u32,
    pub inputs: List<Input>,
    pub result: Option<TermId>,
}

/// An instruction that means something else for each type, after the steps to the part of a value that it works on.
/// The types that it depends on have the numbers from 0 on, so that equal instructions of different functions are one.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Choice {
    steps: List<Step>,
    last: Step,
    pub interfaces: List<TermId>,
}

impl Choice {
    /// The function that is called, with the types that the choice is about still open.
    pub fn callee(&self) -> Option<TermId> {
        (self.last.op == Op::Call).then_some(TermId(self.last.data))
    }
    /// The arguments for the parameters that the called method has itself.
    pub fn own_args(&self, w: &World) -> List<TermId> {
        match (self.last.op, w.terms.get(TermId(self.last.data))) {
            (Op::Call, Term::Proj { args, .. }) => List::from(w.terms.list(args)),
            _ => List::new(),
        }
    }
}

/// What a function does whose body has to wait until all types are known.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Work {
    /// Puts a value of this type into a box of this interface.
    Make(TermId, TermId),
    /// Takes the value out again.
    Take(TermId, TermId),
    /// Finds out whether it is there.
    Test(TermId, TermId),
    /// Puts the bits of a value of this type into a box of this interface, with a number that is only known at run time.
    Create(TermId, TermId),
    /// Takes the bits of one type for those of another, when a box is inside of one of them.
    Cast(TypeId, TypeId, Order),
    Choose(Choice),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Made {
    pub func: FuncId,
    at: Span,
}

#[derive(Default)]
pub(crate) struct Dynamic {
    boxes: Map<TermId, Box>,
    bits: Map<TermId, Bits>,
    /// With the stage of the entry points that can use the function, when it depends on that.
    pub works: Map<(Work, Option<Stage>), Made>,
    /// The types that the source marks with `export`, because parts of the program elsewhere may use them.
    exported: List<TermId>,
    /// What to say about types with resources inside, on targets where a variable cannot have a resource.
    pub refused: Map<TermId, Diag>,
    /// The types about which something has been reported.
    reported: Map<TermId, ()>,
    /// Some value of an interface comes from a mistake, so messages about types that are missing and about sizes would mislead.
    pub is_lost: bool,
    /// The interfaces whose values are used although no type is known for them so far, and where that happens.
    missing: Map<TermId, Span>,
    /// The numbers that the source itself gives to values of an interface, and where.
    written: Map<(TermId, u32), Span>,
    /// How many times in a row choosing brought up something new. More than [`MAX_ROUNDS`] once this has been reported.
    pub rounds: u32,
    /// The type that was found last, its interface, and the function that has such values.
    newest: Option<(TermId, TermId, Span)>,
    /// Interfaces with types that their values can have, and the proofs, from an earlier attempt.
    pub expected: List<(TermId, TermId, TermId)>,
    /// How many types were known when the first stage was left.
    pub at_first_stage: Option<usize>,
}

impl Dynamic {
    pub fn bytes(&self) -> usize {
        let Dynamic {
            boxes,
            bits,
            works,
            exported,
            refused,
            reported,
            is_lost: _,
            missing,
            written,
            rounds: _,
            newest: _,
            expected,
            at_first_stage: _,
        } = self;
        let inside = boxes.values().map(|b| b.members.bytes() + b.bare.bytes());
        let tables = [
            boxes.bytes(),
            bits.bytes(),
            works.bytes(),
            exported.bytes(),
            refused.bytes(),
            reported.bytes(),
            missing.bytes(),
            written.bytes(),
            expected.bytes(),
        ];
        tables.into_iter().chain(inside).sum()
    }
    /// What a function does that has been waiting for all types.
    pub(crate) fn work_of(&self, f: FuncId) -> Option<&Work> {
        let mut all = self.works.iter();
        all.find(|(_, made)| made.func == f).map(|((w, _), _)| w)
    }
    /// The interfaces, each with the types that their values can have, and the proofs.
    pub(crate) fn known_types(&self) -> List<(TermId, TermId, TermId)> {
        let boxes = self.boxes.values();
        let members = boxes.flat_map(|b| b.members.iter().map(|m| (b.interface, m.ty, m.proof)));
        members.collect()
    }
    /// Grows whenever something new has appeared.
    fn measure(&self) -> usize {
        let members: usize = self.boxes.values().map(|b| b.members.len()).sum();
        members + self.boxes.len() + self.bits.len() + self.works.len()
    }
}

// Types.

impl Expansion {
    /// The type for values of an interface.
    fn box_of(&mut self, w: &mut World, interface: TermId) -> Res<usize> {
        let key = w.type_key(interface)?;
        if let Some(i) = self.dynamic.boxes.index_of(&key) {
            return Ok(i);
        }
        let fixed = match w.head(interface) {
            Some((s, _)) => w.value_size(s)?,
            None => None,
        };
        let name = w.code_name_of_type(interface)?;
        let id = self.new_struct(w, &name);
        let bits = self.new_struct(w, &text!("{name}_bits"));
        let pair = self.module.types.vector(Scalar::U32, 2);
        let inner = self.module.types.add(Type::Struct(bits));
        self.module.structs[id].fields = List::from([
            Field::new(w.names.add("rtti"), pair),
            Field::new(w.names.add("type"), pair),
            Field::new(w.names.add("bits"), inner),
        ]);
        let new = Box {
            interface,
            id,
            bits,
            room: Room::Bytes(0, List::new()),
            fixed,
            members: List::new(),
            bare: Map::new(),
            seen: 0,
            asked: None,
        };
        self.dynamic.boxes.insert(key, new);
        let i = self.dynamic.boxes.len() - 1;
        if let Some((ty, proof)) = w.null_differential(interface)? {
            self.add_member(w, interface, ty, proof)?;
        }
        Ok(i)
    }
    /// The size that `sizeof` counts for the values of an interface. `None` when the struct is something else.
    ///
    /// Upstream counts before it knows the types, so larger ones do not change the number.
    pub(crate) fn counted_size(&mut self, id: StructId) -> Option<u64> {
        let at = self.at;
        let b = self.dynamic.boxes.values_mut().find(|b| b.id == id)?;
        b.asked.get_or_insert(at);
        Some(HEADER_SIZE + b.fixed.unwrap_or(DEFAULT_SIZE).next_multiple_of(4))
    }
    /// Warns where a program has got a size for values that need more.
    fn warn_about_sizes(&self, w: &mut World) {
        for b in self.dynamic.boxes.values() {
            let (Some(at), None, &Room::Bytes(size, _)) = (b.asked, b.fixed, &b.room) else {
                continue;
            };
            let size = size.next_multiple_of(4);
            if size > DEFAULT_SIZE {
                let name = w.show(b.interface);
                let (counted, own) = (HEADER_SIZE + DEFAULT_SIZE, HEADER_SIZE + size);
                let what =
                    text!("a value of '{name}' counts as {counted} bytes here, but it has {own}");
                let help = text!(
                    "write '[anyValueSize({size})]' in front of the interface, so that both numbers are the same"
                );
                let d = Diag::new(Severity::Warning, TOO_SMALL, at, what);
                w.diags.push(d.help(help));
            }
        }
    }
    fn new_struct(&mut self, w: &mut World, name: &str) -> StructId {
        self.module.structs.push(StructDef {
            name: w.names.add(name),
            fields: List::new(),
            memory: None,
            outside: None,
            keeps: false,
            declared: None,
            note: None,
            span: Span::NONE,
        })
    }
    /// The type of a value that has an interface as its type, or whose type depends on what is inside such a value.
    pub(crate) fn dynamic_type(&mut self, w: &mut World, t: TermId) -> Res<Option<Type>> {
        let interface = match w.terms.get(t) {
            Term::Dyn(interface) => interface,
            Term::Opened { interface, .. } => interface,
            // An array stays one, so that its elements keep their addresses.
            _ if !w.terms.has_opened(t) || w.as_array(t).is_some() => return Ok(None),
            Term::Mode { .. } => return Ok(None),
            _ => {
                let term = Numbers::default().replace(w, t)?;
                let key = w.type_key(term)?;
                if let Some(b) = self.dynamic.bits.get(&key) {
                    return Ok(Some(Type::Struct(b.id)));
                }
                let name = w.code_name_of_type(t)?;
                let id = self.new_struct(w, &name);
                self.dynamic.bits.insert(
                    key,
                    Bits {
                        term,
                        id,
                        room: Room::Bytes(0, List::new()),
                    },
                );
                return Ok(Some(Type::Struct(id)));
            }
        };
        if w.terms.has_opened(interface) {
            let name = w.show(interface);
            self.unsupported(
                w,
                text!("a value of the interface '{name}', which depends on another value"),
                "pass the type as a generic argument",
            );
            return Ok(Some(Type::Void));
        }
        let i = self.box_of(w, interface)?;
        Ok(Some(Type::Struct(self.dynamic.boxes.entry_at(i).1.id)))
    }
    /// Says that values of an interface can have this type.
    pub(crate) fn add_member(
        &mut self,
        w: &mut World,
        interface: TermId,
        ty: TermId,
        proof: TermId,
    ) -> Res<&mut Member> {
        let i = self.box_of(w, interface)?;
        let key = w.type_key(ty)?;
        let members = &mut self.dynamic.boxes.value_at_mut(i).members;
        let at = members.iter().position(|m| m.key == key);
        let at = at.unwrap_or_else(|| {
            self.dynamic.newest = Some((ty, interface, self.at));
            members.push(Member {
                key,
                ty,
                proof,
                is_requested: false,
                asked: None,
                number: 0,
            });
            members.len() - 1
        });
        Ok(&mut members[at])
    }
    /// Adds the types that the request names.
    pub(crate) fn requested_members(&mut self, w: &mut World) -> Res<()> {
        for c in self.program.conformances.clone() {
            let (ty, interface) = (w.norm(c.ty)?, w.norm(c.interface)?);
            let Some(proof) = w.find_proof(GenericsId(0), ty, interface)? else {
                continue;
            };
            let m = self.add_member(w, interface, ty, proof)?;
            m.is_requested = true;
            m.asked = c.number.or(m.asked);
        }
        for i in 0..self.dynamic.boxes.len() {
            let b = self.dynamic.boxes.entry_at(i).1.clone();
            for (k, m) in b.members.iter().enumerate() {
                let Some(other) = b.members[..k]
                    .iter()
                    .find(|o| m.asked.is_some() && o.asked == m.asked)
                else {
                    continue;
                };
                let (a, c, n) = (w.show(other.ty), w.show(m.ty), m.asked.unwrap_or(0));
                w.diags.push(Diag::error(
                    50105,
                    Span::NONE,
                    text!("the request gives the number {n} to '{a}' and to '{c}', so values of '{}' could not tell them apart", w.show(b.interface)),
                ));
            }
        }
        let mut exported = List::new();
        let mut scopes: List<Sym> = self.modules(w).iter().map(|&m| w.modules[m].root).collect();
        let mut i = 0;
        while i < scopes.len() {
            for s in List::from(w.children_of(scopes[i])) {
                let kind = w.kind(s);
                let inside = matches!(kind, Kind::Namespace | Kind::Struct | Kind::Enum);
                if !inside || w.syms[s].flags & flag::HAS_GENERICS != 0 {
                    continue;
                }
                scopes.push(s);
                if kind != Kind::Namespace && w.syms[s].flags & flag::EXPORT != 0 {
                    let t = w.terms.add(Term::Ref {
                        sym: s,
                        args: ListId::EMPTY,
                    });
                    // Of a name for another type, that type is the candidate.
                    let t = w.norm(t)?;
                    if !t.is_error() && !exported.contains(&t) {
                        exported.push(t);
                    }
                }
            }
            i += 1;
        }
        self.dynamic.exported = exported;
        Ok(())
    }
    /// Adds the exported types that conform to the interfaces of the boxes.
    fn exported_members(&mut self, w: &mut World) -> Res<()> {
        for i in 0..self.dynamic.boxes.len() {
            let b = self.dynamic.boxes.entry_at(i).1;
            let (interface, seen) = (b.interface, b.seen);
            for t in List::from(&self.dynamic.exported[seen..]) {
                if let Some(proof) = w.find_proof(GenericsId(0), t, interface)? {
                    self.add_member(w, interface, t, proof)?;
                }
            }
            self.dynamic.boxes.value_at_mut(i).seen = self.dynamic.exported.len();
        }
        Ok(())
    }
    /// Adds the types that the program asks for with `is` and `as` when their values can come from elsewhere.
    ///
    /// The request may not name them, but only a program that expects such values asks for them.
    fn asked_members(&mut self, w: &mut World) -> Res<()> {
        let mut asked: List<(usize, TermId)> = List::new();
        for (work, _) in self.dynamic.works.keys() {
            if let &(Work::Test(of, ty) | Work::Take(of, ty)) = work
                && let Some(i) = self.dynamic.boxes.index_of(&w.type_key(of)?)
            {
                let key = w.type_key(ty)?;
                let members = &self.dynamic.boxes.entry_at(i).1.members;
                if members.iter().all(|m| m.key != key) {
                    asked.push((i, ty));
                }
            }
        }
        if asked.is_empty() {
            return Ok(());
        }
        let open = self.open_structs(w)?;
        for (i, ty) in asked {
            let b = self.dynamic.boxes.entry_at(i).1;
            let (interface, id) = (b.interface, b.id);
            // Without any type, nothing has ever set such a value.
            let is_unset = b.members.is_empty() && !self.is_optional(id);
            if (is_unset || open.contains(&id))
                && let Some(proof) = w.find_proof(GenericsId(0), ty, interface)?
            {
                self.add_member(w, interface, ty, proof)?;
            }
        }
        Ok(())
    }
    /// The structs that can have something inside which the program has not made itself.
    /// It comes from the host, from another program or from the bits of something else.
    fn open_structs(&mut self, w: &mut World) -> Res<Set<StructId>> {
        let mut next = self.open_types(w);
        let mut open = Set::new();
        let mut seen = Set::new();
        let mut boxes: List<usize> = (0..self.dynamic.boxes.len()).collect();
        loop {
            while let Some(t) = next.pop() {
                if !seen.insert(t) {
                    continue;
                }
                let mut ty = self.module.types.get(t);
                if let Type::Struct(s) = ty {
                    open.insert(s);
                    next.extend(self.module.structs[s].fields.iter().map(|f| f.ty));
                }
                next.extend(ty.inner_mut().copied());
            }
            // What is inside of a value of an interface comes from where the value comes from.
            let is_open = |&i: &usize| {
                let b = self.dynamic.boxes.entry_at(i).1;
                !b.bare.is_empty() || open.contains(&b.id)
            };
            let Some(at) = boxes.iter().position(is_open) else {
                return Ok(open);
            };
            let b = self.dynamic.boxes.entry_at(boxes.swap_remove(at)).1;
            open.insert(b.id);
            for t in b.contents() {
                if !w.terms.has_error(t) {
                    next.push(self.ty(w, t)?);
                }
            }
            self.finish_structs(w)?;
        }
    }
    /// The types of what the program gets from elsewhere.
    fn open_types(&self, w: &mut World) -> List<TypeId> {
        let m = &self.module;
        let is_own = |s: Space| matches!(s, Space::Local | Space::Private | Space::Shared);
        let mut open: Set<TypeId> = Set::new();
        for t in (0..m.types.len() as u32).map(TypeId) {
            match m.types.get(t) {
                Type::Ptr { to, space } if !is_own(space) => open.insert(to),
                Type::StructuredBuffer { elem, .. }
                | Type::ConstantBuffer { elem, .. }
                | Type::ParameterBlock { elem, .. }
                | Type::Node { of: elem, .. } => open.insert(elem),
                _ => false,
            };
        }
        for (_, g) in m.globals.iter().filter(|(_, g)| !is_own(g.space)) {
            open.insert(g.ty);
        }
        for (work, _) in self.dynamic.works.keys() {
            if let &Work::Cast(_, to, _) = work {
                open.insert(to);
            }
        }
        let exports = self.program.exports.iter();
        let exports = exports.filter_map(|e| self.exported_instance(w, e.func));
        for f in m.entries.iter().map(|(_, e)| e.func).chain(exports) {
            let b = &m.funcs[f].body;
            for v in b.params().iter() {
                open.insert(b.values[v]);
            }
        }
        for (_, f) in m.funcs.iter() {
            let b = &f.body;
            for (id, i) in b.insts.iter().filter(|(_, i)| !hands_on(i.op)) {
                let args = b.args(id).iter().filter_map(|a| a.as_value());
                for v in args.chain(i.results.iter()) {
                    open.insert(b.values[v]);
                }
            }
        }
        open.iter().copied().collect()
    }
    /// Whether a struct is inside of an optional somewhere in the program.
    fn is_optional(&self, id: StructId) -> bool {
        let mut optionals = self.optionals.keys();
        optionals.any(|&t| self.holds(t, |s| s == id))
    }
    fn members_of(&mut self, w: &mut World, interface: TermId) -> Res<List<Member>> {
        let i = self.box_of(w, interface)?;
        Ok(self.dynamic.boxes.entry_at(i).1.members.clone())
    }
    /// All combinations of types for some opened values. The interface of one can depend on the type of an earlier one.
    pub(crate) fn choices(
        &mut self,
        w: &mut World,
        interfaces: &[TermId],
    ) -> Res<List<List<(TermId, TermId)>>> {
        let mut all = List::from([List::new()]);
        for &i in interfaces {
            let mut next = List::new();
            for with in all {
                let interface = chosen(w, i, &with)?;
                for m in self.members_of(w, interface)? {
                    let mut with = with.clone();
                    with.push((m.ty, m.proof));
                    next.push(with);
                }
            }
            all = next;
            if all.len() > MAX_CHOICES {
                self.unsupported(
                    w,
                    "a choice between so many combinations of types",
                    "make one choice after the other, each in a function of its own",
                );
                return Ok(List::new());
            }
        }
        Ok(all)
    }
}

/// Gives the opened types of a term numbers from 0 on.
#[derive(Default)]
pub(crate) struct Numbers {
    ids: List<u32>,
    interfaces: List<TermId>,
}

impl Numbers {
    fn replace(&mut self, w: &mut World, t: TermId) -> Res<TermId> {
        w.replace_opened(t, &mut |w, id, interface, proof| {
            let at = self.ids.iter().position(|&i| i == id).unwrap_or_else(|| {
                self.ids.push(id);
                self.interfaces.push(interface);
                self.ids.len() - 1
            });
            w.terms.add(Term::Opened {
                id: at as u32,
                interface,
                proof,
            })
        })
    }
}

/// The term for one choice of the types that it depends on, each with its proof.
fn chosen(w: &mut World, t: TermId, with: &[(TermId, TermId)]) -> Res<TermId> {
    w.replace_opened(t, &mut |_, id, _, proof| {
        let (ty, w) = with[id as usize];
        if proof { w } else { ty }
    })
}

// Instructions.

impl Replace<'_> {
    /// Handles an instruction that has to do with values of interface types. `false` leaves it to the others.
    pub(crate) fn dynamic(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        if self.on_place(c, id) || self.without_box(c, id) {
            return true;
        }
        let i = c.src.insts[id];
        let args = List::from(c.src.args(id));
        match i.op {
            Op::MakeDyn => {
                let to = self.term_of(c, Val::value(i.results.at(0)));
                let Term::Dyn(interface) = self.w.terms.get(to) else {
                    return false;
                };
                let ty = self.term_of(c, args[0]);
                if let Term::Opened {
                    interface: from, ..
                } = self.w.terms.get(ty)
                    && self.w.same_type(from, interface)
                {
                    let v = c.val(args[0], self);
                    self.instead(c, id, v);
                } else if self.w.terms.has_opened(ty) {
                    self.choose(c, id);
                } else {
                    let proof = self.fill(TermId(i.data));
                    let added = self.x.add_member(self.w, interface, ty, proof).map(|_| ());
                    self.caught(added);
                    self.work(c, id, Work::Make(interface, ty));
                }
            }
            Op::OpenDyn => {
                let to = self.term_of(c, Val::value(i.results.at(0)));
                if let Term::Opened { id: number, .. } = self.w.terms.get(to) {
                    let v = c.val(args[0], self);
                    self.opened.insert(number, v);
                    if self.known.is_empty(args[0]) {
                        self.unset.insert(number, ());
                    }
                    self.instead(c, id, v);
                } else {
                    self.take_known(c, id, args[0], to);
                }
            }
            Op::IsDyn | Op::AsType => {
                let from = self.term_of(c, args[0]);
                let ty = match i.op {
                    Op::IsDyn => self.fill(TermId(i.data)),
                    _ => self.term_of(c, Val::value(i.results.at(0))),
                };
                if self.w.terms.has_opened(from) || self.w.terms.has_opened(ty) {
                    self.choose(c, id);
                } else if let Some(inside) = self.known.inside(args[0]) {
                    let keys = (self.w.type_key(inside), self.w.type_key(ty));
                    let same = self.caught(keys.0) == self.caught(keys.1);
                    if i.op == Op::IsDyn {
                        let b = Const::Scalar(Scalar::Bool, same.into());
                        let b = Val::constant(self.x.module.consts.add(b));
                        self.instead(c, id, b);
                    } else if same {
                        self.take_known(c, id, args[0], ty);
                    } else {
                        self.give_nothing(c, id);
                    }
                } else if let Term::Dyn(interface) = self.w.terms.get(from) {
                    let work = match i.op {
                        Op::IsDyn => Work::Test(interface, ty),
                        _ => Work::Take(interface, ty),
                    };
                    self.work(c, id, work);
                } else if self.w.same_type(from, ty) {
                    let v = c.val(args[0], self);
                    self.instead(c, id, v);
                } else {
                    self.give_nothing(c, id);
                }
            }
            Op::CreateDyn => {
                let to = self.term_of(c, Val::value(i.results.at(0)));
                let ty = self.term_of(c, args[1]);
                let Term::Dyn(interface) = self.w.terms.get(to) else {
                    self.x.unsupported(
                        self.w,
                        text!("'createDynamicObject' for something that is no interface"),
                        "name an interface as its first generic argument",
                    );
                    self.give_nothing(c, id);
                    return true;
                };
                if self.w.terms.has_opened(ty) {
                    self.choose(c, id);
                } else {
                    let i = self.x.box_of(self.w, interface);
                    if let Some(i) = self.caught(i) {
                        self.x.dynamic.boxes.value_at_mut(i).bare.insert(ty, ());
                    }
                    if let Some(n) = c.val(args[0], self).as_const::<ConstId>()
                        && let &Const::Scalar(_, n) = self.x.module.consts.get(n)
                    {
                        let at = self.x.at;
                        let written = &mut self.x.dynamic.written;
                        written.get_or_insert_with((interface, n as u32), || at);
                    }
                    self.work(c, id, Work::Create(interface, ty));
                }
            }
            _ if !self.opens => return false,
            // These only hand values on, whatever is in them.
            Op::Var | Op::Store | Op::Break | Op::Next | Op::Continue | Op::Return => {
                self.choose_constants(c, id);
                return false;
            }
            Op::Load if args[0].as_value().is_some() => return false,
            Op::ElemPtr if self.points_to_array(c, args[0]) => return false,
            _ if self.depends(c, id) => self.choose(c, id),
            _ => return false,
        }
        true
    }
    /// Takes a value out of a box whose type the function itself says.
    fn take_known(&mut self, c: &mut Copying<'_>, id: InstId, from: Val, ty: TermId) {
        let interface = self.term_of(c, from);
        match self.w.terms.get(interface) {
            Term::Dyn(i) if !self.known.is_plain(from) => self.work(c, id, Work::Take(i, ty)),
            _ => {
                let v = c.val(from, self);
                self.instead(c, id, v);
            }
        }
    }
    /// The type of an operand as a term.
    pub(crate) fn term_of(&mut self, c: &Copying<'_>, v: Val) -> TermId {
        match v.operand::<TermId>() {
            Operand::Value(v) => self.fill(c.src.values[v]),
            Operand::Const(t) => {
                let t = self.fill(t);
                let r = self.type_of_constant(t);
                self.caught(r).unwrap_or(TermId::ERROR)
            }
        }
    }
    fn type_of_constant(&mut self, t: TermId) -> Res<TermId> {
        Ok(match self.w.terms.get(t) {
            Term::Value { ty, .. } | Term::Composite { ty, .. } | Term::Calc { ty, .. } => ty,
            Term::Text(_) => TermId::STRING,
            Term::Pack(items) => {
                let mut types = List::new();
                for t in List::from(self.w.terms.list(items)) {
                    types.push(self.w.terms.type_of_value(t).unwrap_or(TermId::ERROR));
                }
                self.w.terms.pack_type(&types)
            }
            Term::Ref { sym, args } if self.w.kind(sym) == Kind::Global => {
                let ty = self.w.type_of(sym)?;
                self.w.fill(ty, args)?
            }
            Term::Proj { witness, req, args } if self.w.kind(req) == Kind::Global => {
                let args = self.w.requirement_args(GenericsId(0), witness, args)?;
                let ty = self.w.type_of(req)?;
                self.w.fill(ty, args)?
            }
            _ => TermId::ERROR,
        })
    }
    fn points_to_array(&mut self, c: &Copying<'_>, v: Val) -> bool {
        let t = self.term_of(c, v);
        match self.w.terms.get(t) {
            Term::Mode { ty, .. } => self.w.as_array(ty).is_some(),
            _ => false,
        }
    }
    /// Whether an instruction means something else for each type of an opened value.
    fn depends(&mut self, c: &Copying<'_>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let mut terms: List<TermId> = i.results.iter().map(|r| c.src.values[r]).collect();
        for a in c.src.args(id) {
            terms.push(match a.operand::<TermId>() {
                Operand::Value(v) => c.src.values[v],
                Operand::Const(t) => t,
            });
        }
        if i.op == Op::Call {
            terms.push(TermId(i.data));
        }
        terms.into_iter().any(|t| {
            let t = self.fill(t);
            self.w.terms.has_opened(t)
        })
    }
    /// Computes the constants of an instruction that are only constant for each type.
    pub(crate) fn choose_constants(&mut self, c: &mut Copying<'_>, id: InstId) {
        for a in List::from(c.src.args(id)) {
            let Operand::Const(t) = a.operand::<TermId>() else {
                continue;
            };
            let t = self.fill(t);
            let is_zero = matches!(
                self.w.terms.get(t),
                Term::Composite {
                    items: ListId::EMPTY,
                    ..
                }
            );
            if !self.w.terms.has_opened(t) || is_zero {
                continue;
            }
            let ty = self.term_of(c, a);
            if let Some(v) = self.choose_between(c, Op::AsType, 0, &[a], Some(ty)) {
                self.chosen.insert(t, v);
            }
        }
    }
    /// Replaces an instruction by a call of a function that chooses what it means.
    pub(crate) fn choose(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let args = List::from(c.src.args(id));
        let result = i.results.first().map(|r| self.fill(c.src.values[r]));
        let is_address = |t: TermId| matches!(self.w.terms.get(t), Term::Mode { .. });
        if result.is_some_and(is_address) {
            match i.op {
                Op::FieldPtr | Op::ElemPtr | Op::Call => self.wait(c, id),
                _ => self.no_place(c, Some(id)),
            }
            return;
        }
        match self.choose_between(c, i.op, i.data, &args, result) {
            Some(v) => self.instead(c, id, v),
            None => self.give_nothing(c, id),
        }
    }
    fn choose_between(
        &mut self,
        c: &mut Copying<'_>,
        op: Op,
        data: u32,
        args: &[Val],
        result: Option<TermId>,
    ) -> Option<Val> {
        let mut numbers = Numbers::default();
        let mut steps = Steps::default();
        let inputs = self.inputs(c, args, &mut steps, &mut numbers)?;
        let data = match op {
            Op::Call | Op::MakeDyn | Op::IsDyn => self.numbered(&mut numbers, TermId(data))?.0,
            _ => data,
        };
        let name = match op {
            Op::Call => slag_lower::callee_of(self.w, TermId(data)),
            _ => Sym::NONE,
        };
        let results: List<TypeId> = result
            .iter()
            .map(|&t| Edit::<Generic, Mono>::ty(self, t))
            .collect();
        let result = match result {
            Some(t) => Some(self.numbered(&mut numbers, t)?),
            None => None,
        };
        let mut all = List::new();
        let calls = op == Op::Call || steps.list.iter().any(|s| s.op == Op::Call);
        if calls && numbers.ids.iter().any(|id| self.unset.contains_key(id)) {
            self.w.diags.push(
                Diag::error(
                    50101,
                    self.x.at,
                    "nothing has put a value into the variable of this call, so there is no function to call",
                )
                .help("give the variable a value of a type that conforms to the interface first"),
            );
            return None;
        }
        for id in &numbers.ids {
            let Some(&b) = self.opened.get(id) else {
                self.x.unsupported(
                    self.w,
                    "a value whose type comes from another part of the function",
                    "use the value where it is made, or pass its type as a generic argument",
                );
                return None;
            };
            all.push(self.number_in(c, b));
        }
        all.extend(steps.vals);
        let params: List<TypeId> = all.iter().map(|&v| self.val_type(c, v)).collect();
        let work = Work::Choose(Choice {
            steps: steps.list,
            last: Step {
                op,
                data,
                inputs,
                result,
            },
            interfaces: numbers.interfaces,
        });
        let name = match name {
            Sym::NONE => self.w.names.add(op.name()),
            s => {
                let name = self.x.code_name(self.w, s);
                self.caught(name)?
            }
        };
        let f = self
            .x
            .work_function(work, &params, results.first().copied(), name);
        if op == Op::Call {
            self.x.sites.add(self.x.at, f);
        }
        let new = c.out.emit(Op::Call, f.0, &all, &results);
        Some(match results.is_empty() {
            true => Val::constant(ConstId(0)),
            false => c.out.result(new, 0),
        })
    }
    pub(crate) fn numbered(&mut self, numbers: &mut Numbers, t: TermId) -> Option<TermId> {
        let t = self.fill(t);
        let r = numbers.replace(self.w, t);
        self.caught(r)
    }
    /// Reads the number of the type inside a box.
    fn number_in(&mut self, c: &mut Copying<'_>, b: Val) -> Val {
        let uint = self.x.module.types.scalar(Scalar::U32);
        let pair = self.x.module.types.vector(Scalar::U32, 2);
        let both = c.out.val(Op::Field, 1, &[b], pair);
        let zero = self.x.zero(uint);
        c.out.val(Op::Elem, 0, &[both, Val::constant(zero)], uint)
    }
    /// Replaces an instruction with one operand by a call of a function that does this.
    fn work(&mut self, c: &mut Copying<'_>, id: InstId, work: Work) {
        let vals = c.vals(c.src.args(id), self);
        let to = self.result_type(c, id);
        let v = self.call_work(c, &vals, to, work);
        self.instead(c, id, v);
    }
    fn call_work(&mut self, c: &mut Copying<'_>, vals: &[Val], to: TypeId, work: Work) -> Val {
        let types: List<TypeId> = vals.iter().map(|&v| self.val_type(c, v)).collect();
        let name = match &work {
            Work::Create(i, _) => text!("create_{}", self.w.show(*i)),
            Work::Cast(..) => text!("bits"),
            Work::Make(i, _) => text!("make_{}", self.w.show(*i)),
            Work::Take(_, t) => text!("as_{}", self.w.show(*t)),
            _ => text!("is"),
        };
        let name = self.w.names.add(&name);
        let f = self.x.work_function(work, &types, Some(to), name);
        c.out.val(Op::Call, f.0, vals, to)
    }
    /// Takes the bits of a value for those of another type.
    pub(crate) fn cast_bits(
        &mut self,
        c: &mut Copying<'_>,
        v: Val,
        to: TypeId,
        order: Order,
    ) -> Val {
        let from = self.val_type(c, v);
        let r = self.x.finish_structs(self.w);
        self.caught(r);
        if from != to && (self.x.holds_box(from) || self.x.holds_box(to)) {
            return self.call_work(c, &[v], to, Work::Cast(from, to, order));
        }
        self.bit_cast(c, v, to, order)
    }
}

// The functions that wait for all types.

impl Expansion {
    fn work_function(
        &mut self,
        work: Work,
        types: &[TypeId],
        result: Option<TypeId>,
        name: Name,
    ) -> FuncId {
        let shared = (work, None);
        let known = self.dynamic.works.get(&shared);
        let own = (shared.0.clone(), self.stage);
        if let Some(m) = known.or_else(|| self.dynamic.works.get(&own)) {
            return m.func;
        }
        let params = types.iter().map(|&t| Param {
            mode: match self.module.types.get(t) {
                // A pointer is a value, and other threads see the memory behind an address like that.
                ty if has_to_stay(ty) => Mode::Ref,
                Type::Ptr { .. } => Mode::InOut,
                _ => Mode::In,
            },
            ..Param::default()
        });
        let params = params.collect();
        let result = result.unwrap_or(TypeId(0));
        let func = self.module.funcs.push(Func {
            name,
            params,
            result,
            result_io: None,
            // Its parameters say later which types it takes.
            body: Builder::new(types).finish(),
            inline: Inline::Free,
            library: false,
            span: self.at,
        });
        let made = Made { func, at: self.at };
        self.dynamic.works.insert(shared, made);
        func
    }
    /// Writes the bodies of all functions that depend on which types there are.
    /// Gives `true` when that needed something new, after which it has to be done again.
    pub(crate) fn finish_dynamic(&mut self, w: &mut World) -> Res<bool> {
        let is_unused = self.dynamic.works.is_empty() && self.dynamic.boxes.is_empty();
        if is_unused || self.dynamic.rounds > MAX_ROUNDS {
            return Ok(false);
        }
        let before = self.dynamic.measure() + self.instances.len();
        self.dynamic.missing.clear();
        self.exported_members(w)?;
        self.asked_members(w)?;
        self.number_members(w);
        self.measure_values(w)?;
        for i in 0..self.dynamic.works.len() {
            let ((work, stage), made) = self.dynamic.works.entry_at(i);
            if stage.is_some() && *stage != self.stage {
                continue;
            }
            let (work, made) = (work.clone(), *made);
            self.at = made.at;
            let body = self.work_body(w, &work, made)?;
            self.module.funcs[made.func].body = body;
        }
        if self.dynamic.measure() + self.instances.len() == before {
            self.dynamic.rounds = 0;
            return Ok(false);
        }
        self.dynamic.rounds += 1;
        if self.dynamic.rounds > MAX_ROUNDS {
            self.report_growth(w);
        }
        Ok(true)
    }
    /// Reports that calls through interfaces lead to new types without an end.
    fn report_growth(&mut self, w: &mut World) {
        let Some((ty, interface, at)) = self.dynamic.newest else {
            return;
        };
        let name = match w.head(ty) {
            Some((s, _)) => text!("{}", w.sym_name(s)),
            None => w.show(ty),
        };
        let i = w.show(interface);
        w.diags.push(
            Diag::error(
                55207,
                at,
                text!("calls through interfaces lead to new types again and again, at last to '{name}' for a value of '{i}'"),
            )
            .help(text!("they may do so {MAX_ROUNDS} times in a row, which a method that puts its own type with other arguments into an interface always exceeds")),
        );
    }
    /// Gives each type its number.
    ///
    /// A derivative that nobody has given has zeros in all its bits, so the type for that has the number 0.
    ///
    /// The host can only know those of the types that it names, so these come first.
    /// The others follow in the order of their names, which does not depend on where they are used.
    fn number_members(&mut self, w: &mut World) {
        for b in self.dynamic.boxes.values_mut() {
            let null = b.members.iter().position(|m| w.is_null_differential(m.ty));
            if let Some(n) = null {
                let mut others = b.members.iter().enumerate().filter(|(i, _)| *i != n);
                let null = b.members[n].ty;
                // The numbers are given again in each round.
                if others.any(|(_, m)| m.asked == Some(0))
                    && self.dynamic.reported.insert(null, ()).is_none()
                {
                    let d = Diag::unsupported(
                        Span::NONE,
                        "the number 0 for a type of a value of 'IDifferentiable', which is the one for no derivative",
                        "start the numbers of the types at 1",
                    );
                    w.report_once(d);
                }
                b.members[n].asked = Some(0);
            }
            let own = b.members.iter().filter(|m| m.is_requested).count();
            b.members[own..].sort_by_cached_key(|m| w.full_name(m.ty));
            if IS_OTHER {
                b.members[own..].reverse();
            }
            let taken: List<u32> = b.members.iter().filter_map(|m| m.asked).collect();
            let mut free = (0..).filter(|n| !taken.contains(n));
            for m in b.members.iter_mut() {
                m.number = m.asked.or_else(|| free.next()).unwrap_or(0);
            }
        }
    }
    /// Says for hosts which types the values of an interface can have, and reports interfaces without any.
    pub(crate) fn describe_boxes(&mut self, w: &mut World) -> Res<()> {
        if self.dynamic.is_lost {
            self.dynamic.missing.clear();
        }
        self.drop_values_that_never_are(w)?;
        for (&t, &at) in self.dynamic.missing.iter() {
            let name = w.show(t);
            w.diags.push(
                Diag::error(
                    50100,
                    at,
                    text!("no type is known that a value of '{name}' could have"),
                )
                .help("name the types that the host puts into it with the request"),
            );
        }
        self.dynamic.missing.clear();
        self.report_unsaid(w);
        self.warn_about_sizes(w);
        for i in 0..self.dynamic.boxes.len() {
            let b = self.dynamic.boxes.entry_at(i).1;
            let (id, members) = (b.id, b.members.clone());
            let mut choices = List::new();
            for m in members {
                let name = w.full_name(m.ty);
                choices.push(note::Choice {
                    name: w.names.add(&name),
                    number: m.number,
                    ty: self.ty(w, m.ty)?,
                });
            }
            self.module.structs[id].note = Some(self.note(Note {
                choices: Some(choices),
                ..Note::default()
            }));
        }
        Ok(())
    }
    /// Finds the interfaces without any type whose values can only be in optionals, which then are all `none`.
    /// What the program does with a value behind such a test never runs.
    fn drop_values_that_never_are(&mut self, w: &mut World) -> Res<()> {
        if self.dynamic.missing.is_empty() {
            return Ok(());
        }
        let open = self.open_structs(w)?;
        let missing = core::mem::take(&mut self.dynamic.missing);
        for (&t, &at) in missing.iter() {
            let b = self.dynamic.boxes.get(&w.type_key(t)?);
            if b.is_none_or(|b| open.contains(&b.id) || !self.is_optional(b.id)) {
                self.dynamic.missing.insert(t, at);
            }
        }
        Ok(())
    }
    /// Warns when the source gives a value a number whose type the request does not say.
    ///
    /// The numbers of several such types follow from their names here, and from their first use in upstream.
    /// So a shader that was written with those would silently get values of other types.
    fn report_unsaid(&mut self, w: &mut World) {
        for (&(interface, n), &at) in self.dynamic.written.iter() {
            // This was asked for when the value was made, so the answer is known.
            let key = w.type_key(interface).ok();
            let Some(b) = key.and_then(|key| self.dynamic.boxes.get(&key)) else {
                continue;
            };
            let name = w.show(interface);
            let open = b.members.iter().filter(|m| !m.is_requested).count();
            let what = match b.members.iter().find(|m| m.number == n) {
                Some(m) if m.is_requested || open == 1 => continue,
                Some(m) => text!(
                    "the request does not say which type of '{name}' has the number {n}, so it is '{}' by the order of the names",
                    w.show(m.ty)
                ),
                None if b.members.is_empty() => continue,
                None => text!(
                    "no type of '{name}' has the number {n}, so nobody knows the type of this value"
                ),
            };
            w.diags.push(
                Diag::new(Severity::Warning, UNSAID, at, what)
                    .help("name the types and their numbers in the request"),
            );
        }
    }
    /// Whether something in a type gets its size only when all types are known.
    fn holds_box(&self, t: TypeId) -> bool {
        let boxes = self.dynamic.boxes.values().flat_map(|b| [b.id, b.bits]);
        let bits = self.dynamic.bits.values().map(|b| b.id);
        let open: Set<StructId> = boxes.chain(bits).collect();
        self.holds(t, |s| open.contains(&s))
    }
    /// Reports types that conform to an interface and contain a value of it, for which nothing would be large enough.
    /// Gives whether there are any.
    ///
    /// The way back can lead through the types that values of other interfaces have.
    fn find_circles(&mut self, w: &mut World) -> Res<bool> {
        let ids = self.dynamic.boxes.values().map(|b| b.id);
        let ids: Map<StructId, usize> = ids.enumerate().map(|(i, id)| (id, i)).collect();
        // For each interface the types, each with the interfaces of which it has values.
        let mut inside: List<List<(TermId, List<usize>)>> = List::new();
        for i in 0..ids.len() {
            let mut types = List::new();
            for t in self.dynamic.boxes.entry_at(i).1.contents() {
                let ty = self.ty(w, t)?;
                self.finish_structs(w)?;
                let found = core::cell::RefCell::new(List::new());
                self.holds(ty, |s| {
                    found.borrow_mut().extend(ids.get(&s).copied());
                    false
                });
                types.push((t, found.into_inner()));
            }
            inside.push(types);
        }
        let leads_to = |from: usize, to: usize| {
            let (mut seen, mut open) = (Set::new(), List::from([from]));
            while let Some(i) = open.pop() {
                if i == to {
                    return true;
                }
                if seen.insert(i) {
                    open.extend(
                        inside[i]
                            .iter()
                            .flat_map(|(_, found)| found.iter().copied()),
                    );
                }
            }
            false
        };
        let mut any = false;
        for (i, types) in inside.iter().enumerate() {
            let interface = self.dynamic.boxes.entry_at(i).1.interface;
            let name = w.show(interface);
            let mut circles = 0;
            for (t, found) in types {
                if !found.iter().any(|&f| leads_to(f, i)) {
                    continue;
                }
                if w.is_kept(interface) {
                    // The second half of a reverse derivative would need something for each of the calls.
                    let func = w.as_context_of(*t).unwrap_or(*t);
                    let at = w.head(func).map(|(s, _)| w.syms[s].span);
                    self.report_once(w, func, |f, used| {
                        Diag::error(
                            55201,
                            at.unwrap_or(used),
                            text!("'{f}' calls itself through a value of an interface, so there is no reverse derivative of it"),
                        )
                        .help("use a loop with '[MaxIters(n)]' instead")
                    });
                    any = true;
                    continue;
                }
                circles += 1;
                let at = w.head(*t).map(|(s, _)| w.syms[s].span);
                self.report_once(w, *t, |t, used| {
                    Diag::error(
                        41003,
                        at.unwrap_or(used),
                        text!("a value of '{t}' contains a value of '{name}', which can be a '{t}' again, and so on without an end"),
                    )
                    .help("store the number of an element in a buffer instead of the value")
                });
            }
            if circles > 0 && circles == types.len() {
                let at = w.head(interface).map(|(s, _)| w.syms[s].span);
                self.report_once(w, interface, |i, used| {
                    Diag::error(
                        41002,
                        at.unwrap_or(used),
                        text!("every type that a value of '{i}' could have contains a value of '{i}' again"),
                    )
                });
            }
            any |= circles > 0;
        }
        if !any && let Some(func) = self.deepest_call(w, &inside) {
            any = true;
            self.report_once(w, func, |f, used| {
                let most = crate::diff::DEEPEST;
                let what = text!("a derivative through more than {most} calls, the last of '{f}'");
                let help = "give one of these functions a derivative of its own, with '[ForwardDerivative(...)]' or '[BackwardDerivative(...)]'";
                Diag::unsupported(used, what, help)
            });
        }
        self.dynamic.is_lost |= any;
        Ok(any)
    }
    /// A function at the end of too many calls through interfaces of which each keeps something for the next.
    ///
    /// `inside` has for each box the types with the boxes in them.
    fn deepest_call(&self, w: &World, inside: &[List<(TermId, List<usize>)>]) -> Option<TermId> {
        let boxes = self.dynamic.boxes.values();
        // Those that have as many others inside of each other as there were rounds.
        let mut deep: List<bool> = boxes.map(|b| w.is_kept(b.interface)).collect();
        for _ in 0..crate::diff::DEEPEST {
            let has_deep = |types: &List<(TermId, List<usize>)>| {
                types
                    .iter()
                    .any(|(_, found)| found.iter().any(|&i| deep[i]))
            };
            let next = inside.iter().zip(&deep);
            deep = next.map(|(types, &d)| d && has_deep(types)).collect();
        }
        let i = deep.iter().position(|&d| d)?;
        let (t, _) = inside[i].first()?;
        Some(w.as_context_of(*t).unwrap_or(*t))
    }
    /// Finds out how large the bits in each box have to be. A box can be inside of the value in another one.
    fn measure_values(&mut self, w: &mut World) -> Res<()> {
        if self.find_circles(w)? {
            return Ok(());
        }
        // Measuring one type can bring up new ones, but without a circle this ends.
        loop {
            let known = (self.dynamic.boxes.len(), self.dynamic.bits.len());
            let mut same = true;
            // Boxes inside of others mostly come later, and the size of the outer ones depends on them.
            for i in (0..known.0).rev() {
                let b = self.dynamic.boxes.entry_at(i).1;
                let (id, old, fixed) = (b.bits, b.room.clone(), b.fixed);
                let inside = b.contents();
                let inside = self.without_surplus(w, i, inside, fixed)?;
                let room = self.room_for(w, id, &inside, DEFAULT_SIZE, fixed)?;
                if room != old {
                    self.give_room(w, id, &room);
                    self.dynamic.boxes.value_at_mut(i).room = room;
                    same = false;
                }
            }
            for i in (0..known.1).rev() {
                let Bits {
                    term,
                    id,
                    room: old,
                } = self.dynamic.bits.entry_at(i).1.clone();
                let mut numbers = Numbers::default();
                numbers.replace(w, term)?;
                let mut inside = List::new();
                for with in self.choices(w, &numbers.interfaces)? {
                    let t = chosen(w, term, &with)?;
                    if !inside.contains(&t) {
                        inside.push(t);
                    }
                }
                let room = self.room_for(w, id, &inside, 0, None)?;
                if room != old {
                    self.give_room(w, id, &room);
                    self.dynamic.bits.value_at_mut(i).room = room;
                    same = false;
                }
            }
            if same && known == (self.dynamic.boxes.len(), self.dynamic.bits.len()) {
                return Ok(());
            }
        }
    }
    /// Leaves out what a program copies into a box as nothing but bits, when it is larger than the box.
    ///
    /// Every type that the box can be read as fits into it, so nobody misses the rest.
    fn without_surplus(
        &mut self,
        w: &mut World,
        of: usize,
        types: List<TermId>,
        fixed: Option<u64>,
    ) -> Res<List<TermId>> {
        let Some(given) = fixed else {
            return Ok(types);
        };
        let mut out = List::new();
        for t in types {
            let b = self.dynamic.boxes.entry_at(of).1;
            let is_bare = !b.members.iter().any(|m| m.ty == t);
            let ty = self.ty(w, t)?;
            self.finish_structs(w)?;
            let is_surplus = is_bare
                && self.has_bits(w, t, ty)?
                // More than this cannot be taken apart, which is reported where the room is measured.
                && self
                    .extent(ty)
                    .is_some_and(|(size, _)| size > given && size <= 4 * MAX_LEAVES as u64);
            if !is_surplus {
                out.push(t);
            }
        }
        Ok(out)
    }
    /// The room in which a value of each of these types fits.
    fn room_for(
        &mut self,
        w: &mut World,
        id: StructId,
        types: &[TermId],
        least: u64,
        fixed: Option<u64>,
    ) -> Res<Room> {
        if let &[t] = types {
            let ty = self.ty(w, t)?;
            self.finish_structs(w)?;
            if !self.has_bits(w, t, ty)? && !self.holds(ty, |s| s == id) {
                return Ok(Room::Value(ty));
            }
        }
        let mut size = fixed.unwrap_or(least);
        let mut handles: List<TypeId> = List::new();
        let mut places: Map<TypeId, usize> = Map::new();
        for &t in types {
            let own = self.size_inside(w, t)?;
            match fixed {
                Some(n) if own > n => self.report_size(w, t, own, n),
                _ => size = size.max(own),
            }
            // Types share the places for resources of the same type.
            let ty = self.ty(w, t)?;
            let mut inside = List::new();
            self.handles_in(ty, &mut inside);
            if inside.len() > MAX_LEAVES {
                self.dynamic.is_lost = true;
                let at = w.head(t).map(|(s, _)| w.syms[s].span);
                self.report_once(w, t, |name, used| {
                    let what = text!("a value with so many resources, such as '{name}', inside of a value of an interface");
                    let help = "keep the resources outside of it, and put a 'DescriptorHandle' or an index into it";
                    Diag::unsupported(at.unwrap_or(used), what, help)
                });
                continue;
            }
            let mut taken: Map<TypeId, usize> = Map::new();
            for h in inside {
                let needed = taken.get_or_insert_with(h, || 0);
                *needed += 1;
                let there = places.get_or_insert_with(h, || 0);
                if *needed > *there {
                    *there += 1;
                    handles.push(h);
                }
            }
        }
        Ok(Room::Bytes(size, handles))
    }
    fn give_room(&mut self, w: &mut World, id: StructId, room: &Room) {
        let word = self.module.types.scalar(Scalar::U32);
        self.module.structs[id].fields = match room {
            Room::Bytes(size, handles) => {
                let words = (0..size.div_ceil(4)).map(|i| (text!("word{i}"), word));
                let handles = handles.iter().enumerate();
                let handles = handles.map(|(i, &t)| (text!("resource{i}"), t));
                words
                    .chain(handles)
                    .map(|(name, t)| Field::new(w.names.add(&name), t))
                    .collect()
            }
            Room::Value(t) => List::from([Field::new(w.names.add("value"), *t)]),
        };
    }
    /// The type of the value that this struct for bits has as it is.
    pub(crate) fn stored_whole(&self, t: TypeId) -> Option<TypeId> {
        let Type::Struct(s) = self.module.types.get(t) else {
            return None;
        };
        let boxes = self.dynamic.boxes.values().map(|b| (b.bits, &b.room));
        let bits = self.dynamic.bits.values().map(|b| (b.id, &b.room));
        boxes.chain(bits).find_map(|(id, room)| match room {
            Room::Value(t) if id == s => Some(*t),
            _ => None,
        })
    }
    /// Whether a struct like this is somewhere in a type.
    fn holds(&self, t: TypeId, like: impl Fn(StructId) -> bool) -> bool {
        contains(&self.module.types, &self.module.structs, t, |t| match t {
            Type::Struct(s) => like(s),
            _ => false,
        })
    }
    /// The bytes that a value of this type needs inside of a box.
    fn size_inside(&mut self, w: &mut World, t: TermId) -> Res<u64> {
        if w.terms.has_error(t) {
            // What is wrong with the type has been reported.
            self.dynamic.is_lost = true;
            return Ok(0);
        }
        let ty = self.ty(w, t)?;
        self.finish_structs(w)?;
        let at = w.head(t).map(|(s, _)| w.syms[s].span);
        if let Some((size, _)) = self.extent_inside(ty)
            && size > 4 * MAX_LEAVES as u64
        {
            self.dynamic.is_lost = true;
            self.report_once(w, t, |name, used| {
                let what = text!(
                    "a value of {size} bytes, such as '{name}', inside of a value of an interface"
                );
                let help = "keep the data in a buffer, and put an index into the value";
                Diag::unsupported(at.unwrap_or(used), what, help)
            });
            return Ok(0);
        }
        if let Some((size, _)) = self.extent(ty)
            && self.has_bits(w, t, ty)?
        {
            return Ok(size);
        }
        let name = w.show(t);
        let is_shared = self.holds_cooperative(ty);
        let what = match is_shared {
            true => "a cooperative vector or matrix",
            false => "a resource or sampler",
        };
        let d = Diag::error(
            41014,
            at.unwrap_or(self.at),
            text!("a value of type '{name}' cannot be put into a value of an interface, because it contains something that has no bits"),
        )
        .help(text!("{what} can only be inside of it when this is the only type that values of the interface have"));
        if let Some((size, _)) = self.extent_inside(ty)
            && !is_shared
            && !w.is_unique(t)?
            && !w.holds_com(t)?
        {
            self.dynamic.refused.insert(t, d);
            return Ok(size);
        }
        self.dynamic.is_lost = true;
        self.report_once(w, t, |_, _| d);
        Ok(0)
    }
    /// Whether a value is nothing more than its bits, so that a copy of them is a copy of the value.
    fn has_bits(&self, w: &mut World, t: TermId, ty: TypeId) -> Res<bool> {
        let has_size = self.extent(ty).is_some() && !self.holds_cooperative(ty);
        Ok(has_size && !w.is_unique(t)? && !w.holds_com(t)?)
    }
    /// Whether something in a type belongs to several threads, which only the device can take apart.
    fn holds_cooperative(&self, ty: TypeId) -> bool {
        contains(&self.module.types, &self.module.structs, ty, |t| {
            matches!(t, Type::CoopVec { .. } | Type::CoopMat { .. })
        })
    }
    fn report_size(&mut self, w: &mut World, t: TermId, own: u64, given: u64) {
        let at = w.head(t).map(|(s, _)| w.syms[s].span);
        self.report_once(w, t, |name, used| {
            Diag::error(
                41019,
                at.unwrap_or(used),
                text!("'{name}' is too large for the values of the interface"),
            )
            .note(at.unwrap_or(used), text!("it has {own} bytes, but the interface says that its values have at most {given}"))
            .help("write a larger number into 'anyValueSize', or make the type smaller")
        });
    }
    /// Remembers the first place where an interface is used for whose values no type is known yet.
    fn no_member(&mut self, interface: TermId) {
        let at = self.at;
        self.dynamic.missing.get_or_insert_with(interface, || at);
    }
    fn report_once(&mut self, w: &mut World, t: TermId, d: impl FnOnce(&str, Span) -> Diag) {
        if self.dynamic.reported.insert(t, ()).is_none() {
            let name = w.show(t);
            w.report_once(d(&name, self.at));
        }
    }
    /// The body of a function that waited for all types.
    fn work_body(&mut self, w: &mut World, work: &Work, made: Made) -> Res<Body<Mono>> {
        let old = &self.module.funcs[made.func];
        let params: List<TypeId> = old
            .body
            .params()
            .iter()
            .map(|v| old.body.values[v])
            .collect();
        let to = old.result;
        let mut out = Builder::new(&params);
        out.loc = made.at.start;
        let mut r = Replace::new(self, w, ListId::EMPTY);
        r.outside = Some(made.at);
        let none = Builder::new(&[]).finish();
        let mut c = Copier::new(&none, out);
        let v = c.out.param(0);
        let result = match *work {
            Work::Make(_, ty) => Some(r.pack(&mut c, v, ty, to)),
            Work::Take(_, ty) => Some(r.unpack(&mut c, v, ty, to)),
            Work::Cast(_, to, order) => Some(r.bit_cast(&mut c, v, to, order)),
            Work::Create(interface, _) => {
                let bits = c.out.param(1);
                let i = r.x.box_of(r.w, interface)?;
                if r.x.members_of(r.w, interface)?.is_empty() {
                    r.x.no_member(interface);
                }
                Some(r.fill_box(&mut c, i, v, bits))
            }
            Work::Test(interface, ty) => {
                let key = r.w.type_key(ty)?;
                let members = r.x.members_of(r.w, interface)?;
                Some(match members.iter().find(|m| m.key == key) {
                    Some(m) => {
                        let is = r.number_in(&mut c, v);
                        let wanted = r.x.number_constant(m.number);
                        c.out.val(Op::Eq, 0, &[is, wanted], to)
                    }
                    None => Val::constant(r.x.zero(to)),
                })
            }
            Work::Choose(ref choice) => {
                // Writes the error, if there are too many.
                let few = r.x.choices(r.w, &choice.interfaces);
                let few = r.caught(few).is_some_and(|all| all.len() <= MAX_CHOICES);
                let to = choice.last.result.is_some().then_some(to);
                match few {
                    true => {
                        let (out, v) = r.cases(c.out, choice, &mut List::new(), to);
                        c = Copier::new(&none, out);
                        v
                    }
                    false => to.map(|t| Val::constant(r.x.zero(t))),
                }
            }
        };
        let result: List<Val> = result.into_iter().collect();
        c.out.emit(Op::Return, 0, &result, &[]);
        match r.stop {
            Some(stop) => Err(stop),
            None => Ok(c.out.finish()),
        }
    }
    fn number_constant(&mut self, n: u32) -> Val {
        let c = Const::Scalar(Scalar::U32, n as u64);
        Val::constant(self.module.consts.add(c))
    }
}

impl Replace<'_> {
    /// Chooses the types that have not been chosen yet, and then does what the instruction means for them.
    fn cases(
        &mut self,
        out: Builder<Mono>,
        choice: &Choice,
        with: &mut List<(TermId, TermId)>,
        to: Option<TypeId>,
    ) -> (Builder<Mono>, Option<Val>) {
        let at = with.len();
        let Some(&interface) = choice.interfaces.get(at) else {
            return self.one_case(out, choice, with, to);
        };
        let interface = chosen(self.w, interface, with);
        let interface = self.caught(interface).unwrap_or(TermId::ERROR);
        let members = self.x.members_of(self.w, interface);
        let members = self.caught(members).unwrap_or_default();
        let nothing = to.map(|t| match IS_OTHER {
            false => Val::constant(self.x.zero(t)),
            true => Val::constant(self.x.module.consts.add(Const::Undef(t))),
        });
        if members.is_empty() {
            self.x.no_member(interface);
            return (out, nothing);
        }
        if let &[m] = &members[..] {
            with.push((m.ty, m.proof));
            let r = self.cases(out, choice, with, to);
            with.pop();
            return r;
        }
        let mut out = out;
        let numbers: List<Val> = members
            .iter()
            .map(|m| self.x.number_constant(m.number))
            .collect();
        let mut cases: List<(&[Val], bool)> = numbers.chunks(1).map(|n| (n, false)).collect();
        cases.push((&[], true));
        let results: List<TypeId> = to.into_iter().collect();
        let i = out.begin_switch(out.param(at), &cases, &results);
        for (n, m) in members.iter().enumerate() {
            out.open(i, n, &[]);
            with.push((m.ty, m.proof));
            let (inner, v) = self.cases(out, choice, with, to);
            out = inner;
            with.pop();
            let v: List<Val> = v.into_iter().collect();
            out.jump(Op::Break, i, &v);
            out.close();
        }
        // A number that no type has can only come from the host.
        out.open(i, members.len(), &[]);
        let v: List<Val> = nothing.into_iter().collect();
        out.jump(Op::Break, i, &v);
        out.close();
        let v = to.map(|_| out.result(i, 0));
        (out, v)
    }
    /// Appends the instructions as they are for the chosen types.
    fn one_case(
        &mut self,
        out: Builder<Mono>,
        choice: &Choice,
        with: &[(TermId, TermId)],
        to: Option<TypeId>,
    ) -> (Builder<Mono>, Option<Val>) {
        let known = |r: &mut Self, t: TermId| {
            let t = chosen(r.w, t, with);
            r.caught(t).unwrap_or(TermId::ERROR)
        };
        let steps = || choice.steps.iter().chain([&choice.last]);
        let mut types = List::new();
        for i in steps().flat_map(|s| &s.inputs) {
            if let &Input::Value(t, _) = i {
                types.push(known(self, t));
            }
        }
        let mut b = Builder::<Generic>::new(&types);
        b.loc = out.loc;
        let (mut ids, mut params) = (List::new(), 0..);
        for s in steps() {
            let mut args = List::new();
            for i in &s.inputs {
                args.push(match *i {
                    Input::Const(t) => Val::constant(known(self, t)),
                    Input::Value(..) => b.param(params.next().unwrap_or(0)),
                    Input::Step(n) => b.result(ids[n as usize], 0),
                });
            }
            let data = match s.op {
                Op::Call | Op::MakeDyn | Op::IsDyn => known(self, TermId(s.data)).0,
                _ => s.data,
            };
            let results: List<TermId> = s.result.iter().map(|&t| known(self, t)).collect();
            ids.push(b.emit(s.op, data, &args, &results));
        }
        let result = choice.last.result.map(|t| known(self, t));
        let src = b.finish();

        let mut c = Copier::new(&src, out);
        let mut back = List::new();
        for (n, &t) in types.iter().enumerate() {
            let given = c.out.param(choice.interfaces.len() + n);
            let from = self.val_type(&c, given);
            let (inner, is_address) = match self.w.terms.get(t) {
                Term::Mode { ty, .. } => (ty, true),
                _ => (t, false),
            };
            let wanted = Edit::<Generic, Mono>::ty(self, inner);
            let v = match self.x.module.types.get(from) {
                Type::Ptr { to, .. } if is_address && to != wanted => {
                    let old = c.out.val(Op::Load, 0, &[given], to);
                    let old = self.unpack(&mut c, old, inner, wanted);
                    let address = self.x.module.types.ptr(wanted, Space::Local);
                    let own = c.out.val(Op::Var, Name::NONE.0, &[], address);
                    c.out.emit(Op::Store, 0, &[own, old], &[]);
                    back.push((given, to, own, inner, wanted));
                    own
                }
                _ if is_address => given,
                _ => self.unpack(&mut c, given, t, wanted),
            };
            c.map(src.params().at(n), v);
        }
        for &id in &ids {
            if !self.inst(&mut c, id) {
                c.copy(id, self);
            }
            if c.out.ended() {
                // The host allows no more work, so the rest would use values that were never made.
                return (c.out, to.map(|t| Val::constant(self.x.zero(t))));
            }
        }
        for (given, to, own, inner, wanted) in back {
            let new = c.out.val(Op::Load, 0, &[own], wanted);
            // The value keeps its type, so only the bits go back.
            let (given, new) = match self.bits_in(to) {
                Some(bits) => {
                    let address = self.x.module.types.ptr(bits, Space::Local);
                    let new = self.bit_cast(&mut c, new, bits, Order::Box);
                    (c.out.val(Op::FieldPtr, 2, &[given], address), new)
                }
                None => (given, self.pack(&mut c, new, inner, to)),
            };
            c.out.emit(Op::Store, 0, &[given, new], &[]);
        }
        let last = ids.last().and_then(|&id| src.result(id));
        let v = match (last, result, to) {
            (Some(r), Some(t), Some(to)) => {
                let v = c.val(Val::value(r), self);
                Some(self.pack(&mut c, v, t, to))
            }
            _ => None,
        };
        (c.out, v)
    }
    /// Makes the form for a type that is only known at run time from a value of type `ty`.
    fn pack(&mut self, c: &mut Copying<'_>, v: Val, ty: TermId, to: TypeId) -> Val {
        self.repack(c, v, ty, to, |r, c, v, ty, to| {
            let boxes = &r.x.dynamic.boxes;
            let Type::Struct(s) = r.x.module.types.get(to) else {
                return r.bit_cast(c, v, to, Order::Box);
            };
            let Some(i) = boxes.values().position(|b| b.id == s) else {
                return r.bit_cast(c, v, to, Order::Box);
            };
            let members = &boxes.entry_at(i).1.members;
            // This was asked for when the type became a member, so the answer is known.
            let key = r.w.type_key(ty).ok();
            let number = members
                .iter()
                .find(|m| Some(m.key) == key)
                .map_or(0, |m| m.number);
            let number = r.x.number_constant(number);
            r.fill_box(c, i, number, v)
        })
    }
    /// A box with this number for the type, and with the bits of a value.
    fn fill_box(&mut self, c: &mut Copying<'_>, i: usize, number: Val, v: Val) -> Val {
        let b = self.x.dynamic.boxes.entry_at(i).1;
        let (id, bits) = (b.id, b.bits);
        let bits = self.x.module.types.add(Type::Struct(bits));
        let bits = self.bit_cast(c, v, bits, Order::Box);
        let pair = self.x.module.types.vector(Scalar::U32, 2);
        let parts = [number, self.x.number_constant(0)];
        let number = match self.consts(&parts) {
            Some(parts) => Val::constant(self.x.composite(pair, parts)),
            None => c.out.val(Op::Make, 0, &parts, pair),
        };
        let header = Val::constant(self.x.zero(pair));
        let to = self.x.module.types.add(Type::Struct(id));
        c.out.val(Op::Make, 0, &[header, number, bits], to)
    }
    /// The opposite of [`Replace::pack`].
    fn unpack(&mut self, c: &mut Copying<'_>, v: Val, ty: TermId, to: TypeId) -> Val {
        self.repack(c, v, ty, to, |r, c, v, _, to| {
            let from = r.val_type(c, v);
            let v = match r.bits_in(from) {
                Some(bits) => c.out.val(Op::Field, 2, &[v], bits),
                None => v,
            };
            r.bit_cast(c, v, to, Order::Box)
        })
    }
    /// The type of the third field of a box, which has the bits of its value.
    fn bits_in(&mut self, t: TypeId) -> Option<TypeId> {
        let Type::Struct(s) = self.x.module.types.get(t) else {
            return None;
        };
        let bits = self.x.dynamic.boxes.values().find(|b| b.id == s)?.bits;
        Some(self.x.module.types.add(Type::Struct(bits)))
    }
    /// Applies a function to each element of an array, or to the value when it is none.
    fn repack(
        &mut self,
        c: &mut Copying<'_>,
        v: Val,
        ty: TermId,
        to: TypeId,
        f: fn(&mut Self, &mut Copying<'_>, Val, TermId, TypeId) -> Val,
    ) -> Val {
        let from = self.val_type(c, v);
        if from == to {
            return v;
        }
        if self.w.terms.has_error(ty) {
            // What is wrong with the type has been reported.
            return Val::constant(self.x.module.consts.add(Const::Undef(to)));
        }
        let types = &self.x.module.types;
        let (Type::Array { elem: a, len, .. }, Type::Array { elem: b, .. }, Some((elem, _))) =
            (types.get(from), types.get(to), self.w.as_array(ty))
        else {
            return f(self, c, v, ty, to);
        };
        if len as usize > MAX_LEAVES {
            self.x.unsupported(
                self.w,
                text!("an array of {len} values whose type is only known at run time"),
                "use a shorter array, or fill it in a loop",
            );
            return Val::constant(self.x.module.consts.add(Const::Undef(to)));
        }
        let mut items = List::new();
        for i in 0..len {
            let i = self.x.number_constant(i);
            let x = c.out.val(Op::Elem, 0, &[v, i], a);
            items.push(self.repack(c, x, elem, b, f));
        }
        c.out.val(Op::Make, 0, &items, to)
    }
}
