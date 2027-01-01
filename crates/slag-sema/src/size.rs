//! `sizeof` and `alignof`, and what they give for types whose size is the same on every target.
//!
//! A size can be a generic argument, so it gets a number here if it can, before a target is chosen.
//! Otherwise its term stays, and gets its number in the expanded program.
//!
//! There are two terms, because upstream has two answers for a `bool`.
//! `sizeof` of a type that is known where it is written has no layout, and a `bool` is one byte in it.
//! With a layout, a `bool` is as large as in the memory of most targets, and `sizeof(T)` of a generic parameter always has one.
//! What decides is how the fields are declared, not how their struct is named.
//! So a struct whose fields depend on generic parameters always has a layout, and one whose fields do not never has, even where its own arguments are open.
//! Both count without the padding after the last field, unlike the layouts of memory.
//!
//! The first answer also counts the static variables of a struct, although no value holds them.
//! Programs that work with upstream may rely on that number, so it is the same here, and a warning tells the other one.
//! When the type of such a variable depends on the size of its struct, only the second answer is left.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Code, Diag, List, Map, Severity, Span, Stop, text};
use slag_ir::{Calc, Scalar, Term, TermId};
use slag_syntax::ExprId;

/// A size that counts static variables.
const WITH_STATICS: Code = Code::own(207);

/// Bytes and alignment of a type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Size {
    bytes: u64,
    align: u64,
}

/// What a size counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Count {
    /// Everything that the source calls a variable of a struct.
    Written,
    /// The same without the static variables.
    Fields,
    /// The fields, with a `bool` as large as in memory.
    Stored,
}

/// How many types may lie in each other. More have no known size.
///
/// Structs that contain themselves are refused before, but arrays of arrays can go as deep as the source does.
const MAX_NESTED: u32 = 160;

/// What is known already. Structs can contain the same ones so often that nobody could count each of them.
type Known = Map<TermId, Option<Size>>;

const EMPTY: Size = Size { bytes: 0, align: 1 };

impl Size {
    fn then(self, next: Size) -> Option<Size> {
        let at = self.bytes.checked_next_multiple_of(next.align)?;
        Some(Size {
            bytes: at.checked_add(next.bytes)?,
            align: self.align.max(next.align),
        })
    }
    fn times(self, n: i64) -> Option<Size> {
        let n = u64::try_from(n).ok()?;
        let Some(before) = n.checked_sub(1) else {
            return Some(EMPTY);
        };
        let stride = self.bytes.checked_next_multiple_of(self.align)?;
        Some(Size {
            bytes: stride.checked_mul(before)?.checked_add(self.bytes)?,
            align: self.align,
        })
    }
}

impl World {
    /// The value of a term that asks something about types. It stays as it is when that depends on generic arguments or on the target.
    pub(crate) fn measured(&mut self, t: TermId) -> Res<TermId> {
        let Term::Calc { op, ty, args } = self.terms.get(t) else {
            return Ok(t);
        };
        // Terms compare two types themselves, unless one of them had to wait for the program.
        if let (Calc::Same, &[a, b]) = (op, self.terms.list(args))
            && !self.is_open(a)
            && !self.is_open(b)
        {
            return Ok(self.terms.value(ty, (a == b) as u64));
        }
        if !matches!(op, Calc::SizeOf | Calc::AlignOf) {
            return Ok(t);
        }
        let args = List::from(self.terms.list(args));
        let is_stored = args.len() > 1;
        let is_open = self.is_open(args[0]);
        if is_stored && (is_open || args[1] != self.scalar_layout()) || self.is_endless(args[0])? {
            return Ok(t);
        }
        let mut size = None;
        if !is_stored {
            size = self.written_size(args[0], t)?;
        }
        // The other answer is also the one for what the first cannot measure.
        if size.is_none() && !is_open {
            size = self.size_of(args[0], Count::Stored, 0, &mut Map::new())?;
        }
        Ok(match size {
            Some(s) => {
                let n = if op == Calc::SizeOf { s.bytes } else { s.align };
                self.terms.value(ty, n)
            }
            None => t,
        })
    }
    /// The size of a type with its static variables. `None` when nothing or only a target knows it, or when it depends on itself.
    ///
    /// `asked` is the term that this answers.
    fn written_size(&mut self, t: TermId, asked: TermId) -> Res<Option<Size>> {
        self.sizing.push((asked, self.asked.len()));
        let size = self.size_of(t, Count::Written, 0, &mut Map::new());
        self.sizing.pop();
        match size {
            Err(Stop::Circle(1)) => Ok(None),
            Err(Stop::Circle(n)) => Err(Stop::Circle(n - 1)),
            size => size,
        }
    }
    /// Stops when a question that is still open has led to a size that now asks for it.
    pub(crate) fn leave_circle(&self, ask: Ask) -> Res<()> {
        let first = self.asked.iter().rposition(|&a| a == ask);
        let is_inside = |&&(_, before): &&(_, usize)| first.is_some_and(|at| before > at);
        match self.sizing.iter().filter(is_inside).count() {
            0 => Ok(()),
            n => Err(Stop::Circle(n)),
        }
    }
    fn size_of(
        &mut self,
        t: TermId,
        how: Count,
        depth: u32,
        known: &mut Known,
    ) -> Res<Option<Size>> {
        self.meter.work(1);
        if depth > MAX_NESTED {
            return Ok(None);
        }
        if let Some(&size) = known.get(&t) {
            return Ok(size);
        }
        // A static variable can have the type of the struct that it is in.
        known.insert(t, None);
        let size = self.count(t, how, depth + 1, known)?;
        known.insert(t, size);
        Ok(size)
    }
    fn count(&mut self, t: TermId, how: Count, depth: u32, known: &mut Known) -> Res<Option<Size>> {
        let is_stored = how == Count::Stored;
        if let Some(s) = t.as_scalar() {
            let bytes = match s {
                Scalar::Bool if is_stored => 4,
                Scalar::Bool => 1,
                s => s.bits() as u64 / 8,
            };
            return Ok(Some(Size {
                bytes,
                align: bytes,
            }));
        }
        if t == TermId::VOID {
            return Ok(Some(EMPTY));
        }
        if let Term::Norm { ty, .. } = self.terms.get(t) {
            return self.size_of(ty, how, depth, known);
        }
        let line = self.as_vector(t).or_else(|| self.as_array(t));
        let repeated = match line.or_else(|| self.as_coop_vec(t)) {
            Some((elem, n)) => Some((elem, self.terms.as_int(n))),
            None => self.as_matrix(t).map(|[elem, rows, cols, _]| {
                let n = self.terms.as_int(rows).zip(self.terms.as_int(cols));
                (elem, n.and_then(|(r, c)| r.checked_mul(c)))
            }),
        };
        if let Some((elem, n)) = repeated {
            let elem = self.size_of(elem, how, depth, known)?;
            return Ok(elem.zip(n).and_then(|(e, n)| e.times(n)));
        }
        if let Some(inner) = self.optional_content(t) {
            let inner = self.norm(inner)?;
            if self.pointee(inner).is_some() {
                // A null pointer says that there is no value.
                return self.size_of(inner, how, depth, known);
            }
            let inner = self.size_of(inner, how, depth, known)?;
            // The two answers differ here as well.
            return Ok(inner.and_then(|i| match is_stored {
                true => i.then(Size { bytes: 4, align: 4 }),
                false => Size { bytes: 1, align: 1 }.then(i),
            }));
        }
        if let Some(e) = self.is_enum(t) {
            let tag = self.tag_type(e)?;
            return self.size_of(tag, how, depth, known);
        }
        let Term::Ref { sym, args } = self.terms.get(t) else {
            return Ok(None);
        };
        // Another module may say what stands behind the name, and then it has other fields.
        if !self.is_linked && self.terms.is_decided_later(sym) {
            return Ok(None);
        }
        if let Some(n) = self.as_number(sym) {
            return self.size_of(TermId::scalar(n), how, depth, known);
        }
        let mut parts = List::new();
        if sym == self.known.tuple {
            let Term::Pack(items) = self.terms.get(self.terms.list(args)[0]) else {
                return Ok(None);
            };
            parts.extend_from_slice(self.terms.list(items));
        } else if self.kind(sym) == Kind::Struct && !self.magic.contains_key(&sym) {
            if let Some(b) = self.struct_base(sym)? {
                let ty = self.type_of(b)?;
                parts.push(self.fill(ty, args)?);
            }
            let fields = match how {
                Count::Written => self.variables_of(sym)?,
                _ => self.fields_of(sym)?,
            };
            for f in fields {
                let ty = match self.type_of(f) {
                    Err(stop @ Stop::Circle(_)) => {
                        self.circular.insert(sym);
                        return Err(stop);
                    }
                    ty => ty?,
                };
                // Without a layout, a generic parameter in the type of a field has no size, whatever the struct has for it.
                parts.push(match is_stored {
                    true => self.fill(ty, args)?,
                    false => ty,
                });
            }
            // The answer must not depend on which of the questions in a circle came first.
            if how == Count::Written && self.circular.contains(&sym) {
                return Ok(None);
            }
        } else if !self.is_search(t) {
            // A search for hits has no fields in upstream's library.
            return Ok(None);
        }
        let mut size = Some(EMPTY);
        for p in parts {
            let next = self.size_of(p, how, depth, known)?;
            size = size.zip(next).and_then(|(a, b)| a.then(b));
        }
        Ok(size)
    }
}

impl World {
    fn scalar_layout(&mut self) -> TermId {
        let sym = self.library_type("rules scalar", |k| k.scalar_layout);
        self.terms.reference(sym, &[])
    }
}

impl Fx<'_> {
    /// `sizeof` or `alignof` of a type or of the type of a value.
    pub(crate) fn measure(
        &mut self,
        op: Calc,
        of: ExprId,
        layout: Option<ExprId>,
        span: Span,
    ) -> Res<NodeId> {
        let int = TermId::scalar(Scalar::I32);
        let n = self.undecided(of)?;
        let is_type = match self.t.nodes[n].kind {
            NodeKind::Type(_) => true,
            // A generic type, whose parameters may all have defaults.
            NodeKind::Overload(set) => self.w.kind(self.t.cands(set)[0].sym).is_type(),
            _ => false,
        };
        let t = if is_type {
            let t = self.as_type(n)?;
            self.w.as_value_type(t)
        } else {
            self.ty(n)
        };
        if t.is_error() {
            return Ok(self.error_node(span));
        }
        if matches!(t, TermId::OVERLOAD | TermId::INIT_LIST) {
            let d = Diag::error(30099, span, "only types and values have a size");
            self.report(d.help("write a type, a variable or a call"));
            return Ok(self.error_node(span));
        }
        let scalar = self.w.scalar_layout();
        let layout = match layout {
            Some(e) => match self.layout(e)? {
                Some(l) => l,
                None => return Ok(self.error_node(span)),
            },
            None => scalar,
        };
        let args = [t, layout];
        let mut is_known = layout == scalar;
        if is_known && self.w.is_open(t) {
            let asked = self.w.terms.calc(op, int, &args[..1]);
            is_known = self.w.written_size(t, asked)?.is_some();
        }
        let asked = self.w.terms.calc(op, int, &args[..2 - is_known as usize]);
        // A static variable without a written type can ask for the size of its own struct, which counts the variable.
        if self.wants_type {
            return Ok(self.constant_node(asked, int, span));
        }
        let v = self.w.norm(asked)?;
        if is_known {
            self.warn_about_statics(op, t, asked, span)?;
        }
        Ok(self.constant_node(v, int, span))
    }
    /// Says when static variables make a number larger than what a value needs.
    fn warn_about_statics(&mut self, op: Calc, t: TermId, asked: TermId, span: Span) -> Res<()> {
        let all = self.w.written_size(t, asked)?;
        let fields = self.w.size_of(t, Count::Fields, 0, &mut Map::new())?;
        let (Some(all), Some(fields)) = (all, fields) else {
            return Ok(());
        };
        let (what, all, fields) = match op {
            Calc::SizeOf => ("size", all.bytes, fields.bytes),
            _ => ("alignment", all.align, fields.align),
        };
        if all != fields {
            let t = self.w.show(t);
            let d = Diag::new(
                Severity::Warning,
                WITH_STATICS,
                span,
                text!(
                    "this {what} of '{t}' counts static variables too, although no value holds them"
                ),
            );
            self.report(
                d.here(text!("this is {all}, and {fields} without them"))
                    .help("declare them in an 'extension' of their struct to leave them out"),
            );
        }
        Ok(())
    }
    /// A type that names the rules of a layout.
    fn layout(&mut self, e: ExprId) -> Res<Option<TermId>> {
        let n = self.expr(e)?;
        let span = self.span(n);
        if self.is_error(n) {
            return Ok(None);
        }
        let l = match self.t.nodes[n].kind {
            NodeKind::Type(_) => self.as_type(n)?,
            _ => TermId::VOID,
        };
        if l.is_error() {
            return Ok(None);
        }
        let wanted = self.w.library_type("layout", |k| k.layout);
        let wanted = self.w.terms.reference(wanted, &[]);
        if self.w.find_proof(self.cx, l, wanted)?.is_none() {
            let d = Diag::error(30086, span, "this is not the name of a layout");
            self.report(d.help("write 'ScalarDataLayout', 'Std430DataLayout' or another type that conforms to 'IBufferDataLayout'"));
            return Ok(None);
        }
        Ok(Some(l))
    }
}
