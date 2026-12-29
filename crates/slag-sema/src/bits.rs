//! Fields of some bits, such as `uint a : 5;`, and the fields in memory that hold them.
//!
//! Neighbours share one unsigned integer that is as wide as the widest of their types.
//! Such a field has no declaration of its own. It is a member that no name can mean and that no constructor asks for.

use crate::check::Fx;
use crate::world::*;
use slag_base::{Diag, List, Text, text};
use slag_ir::{Scalar, Sym, TermId};
use slag_syntax::{Ast, DeclId, ModKind, Word};

/// How neighbours share an integer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Packing {
    /// The first field has the lowest bits, and types of different sizes may share.
    #[default]
    Dense,
    /// The first field has the lowest bits, and another size of type starts a new integer.
    Msvc,
    /// As [`Packing::Msvc`], but the first field has the highest bits.
    MsvcFromTop,
}

/// Where the bits of a field are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bits {
    /// The field in memory that holds them.
    pub within: Sym,
    pub start: u32,
    pub width: u32,
}

/// Neighbours that share an integer.
#[derive(Default)]
struct Group {
    fields: List<(Sym, u32)>,
    /// The bits that they take together, and those of the widest type.
    used: u32,
    width: u32,
    /// The bits of the type of the last one.
    last: u32,
}

impl World {
    /// The fields of a struct in the order in memory, without those of the struct it inherits from.
    pub fn fields_of(&mut self, s: Sym) -> Res<List<Sym>> {
        let members = List::from(self.children_of(s));
        if !members.iter().any(|&m| self.kind(m) == Kind::Bits) {
            return Ok(members
                .into_iter()
                .filter(|&m| self.kind(m) == Kind::Field)
                .collect());
        }
        if let Some(fields) = self.packed.get(&s) {
            return Ok(fields.clone());
        }
        // The types come first, because finding them may have to start again.
        for &m in &members {
            if self.kind(m) == Kind::Bits {
                self.type_of(m)?;
            }
        }
        let fields = self.fact(|w| w.pack(&members))?;
        self.packed.insert(s, fields.clone());
        Ok(fields)
    }
    /// The fields of a struct in the order in memory, and between them the static variables, where the source has them.
    pub(crate) fn variables_of(&mut self, s: Sym) -> Res<List<Sym>> {
        self.fields_of(s)?;
        let mut out = List::new();
        for m in List::from(self.children_of(s)) {
            let v = match self.kind(m) {
                Kind::Field | Kind::Global => m,
                Kind::Bits => match self.bits.get(&m) {
                    Some(b) => b.within,
                    None => continue,
                },
                _ => continue,
            };
            if out.last() != Some(&v) {
                out.push(v);
            }
        }
        Ok(out)
    }
    /// The bits that a field has. `None` for one that is alone in its place.
    pub fn bits_of(&mut self, field: Sym) -> Res<Option<Bits>> {
        if self.kind(field) != Kind::Bits {
            return Ok(None);
        }
        self.fields_of(self.syms[field].parent)?;
        Ok(self.bits.get(&field).copied())
    }
    /// Whether a field only holds the bits of others.
    pub fn is_shared_by_bits(&self, field: Sym) -> bool {
        // A struct that is made as a whole has no fields of some bits.
        let is_made = |s| self.has(s, flag::MADE);
        self.kind(field) == Kind::Field && is_made(field) && !is_made(self.syms[field].parent)
    }
    /// The fields of a struct as the source has them, whether they share an integer or not.
    pub(crate) fn written_fields(&self, s: Sym) -> List<Sym> {
        let all = self.children_of(s).iter().copied();
        all.filter(|&m| matches!(self.kind(m), Kind::Field | Kind::Bits))
            .collect()
    }
    /// The number of bits that stands at a field. Structs with the same numbers put their fields into the same places.
    pub(crate) fn written_bits(&self, field: Sym) -> Option<u32> {
        let ast = self.ast_of(field);
        let mut mods = ast.mods(self.syms[field].decl).iter();
        mods.find(|m| m.kind == ModKind::BitField).map(|m| m.data)
    }
    fn pack(&mut self, members: &[Sym]) -> Res<List<Sym>> {
        let mut out = List::new();
        let mut count = 0;
        let mut group = Group::default();
        for &m in members {
            match self.kind(m) {
                Kind::Bits => {}
                k => {
                    // Functions and types do not separate their neighbours, but every kind of variable does.
                    if matches!(k, Kind::Field | Kind::Global | Kind::Property) {
                        self.finish(&mut group, &mut out, &mut count);
                    }
                    if k == Kind::Field {
                        out.push(m);
                    }
                    continue;
                }
            }
            let Some((width, of)) = self.widths(m)? else {
                continue;
            };
            let alone = self.packing != Packing::Dense && group.last != of;
            let full = group.used + width > of.max(group.width);
            if width == 0 || alone || full {
                self.finish(&mut group, &mut out, &mut count);
            }
            group.fields.push((m, width));
            group.used += width;
            group.width = group.width.max(of);
            group.last = of;
        }
        self.finish(&mut group, &mut out, &mut count);
        Ok(out)
    }
    /// The bits that a field asks for, and those of its type. `None` when it was wrong.
    fn widths(&mut self, field: Sym) -> Res<Option<(u32, u32)>> {
        let ty = self.type_of(field)?;
        let at = self.syms[field].span;
        let ast = self.ast_of(field);
        let mut mods = ast.mods(self.syms[field].decl).iter();
        let Some(m) = mods.find(|m| m.kind == ModKind::BitField) else {
            return Ok(None);
        };
        let of = match ty.as_scalar() {
            Some(Scalar::Bool) | None => None,
            Some(s) if s.is_float() => None,
            Some(s) => Some(s.bits()),
        };
        if ty.is_error() {
            return Ok(None);
        }
        let Some(of) = of else {
            let shown = self.show(ty);
            let what = text!("only integers can have a number of bits, but this is '{shown}'");
            self.diags
                .push(Diag::error(31301, at, what).help("use 'int' or 'uint'"));
            return Ok(None);
        };
        if m.data > of {
            let shown = self.show(ty);
            let what = text!("'{shown}' has only {of} bits");
            self.diags.push(
                Diag::error(31300, at, what)
                    .here(text!("this asks for {}", m.data))
                    .help(text!("write at most ': {of}', or use a wider type")),
            );
            return Ok(None);
        }
        if m.data == 0 && self.packing == Packing::Msvc {
            self.diags.push(
                Diag::error(
                    31302,
                    m.span,
                    "a field without bits has no meaning with '-bitfield-packing-rules msvc'",
                )
                .help("remove the field"),
            );
        }
        Ok(Some((m.data, of)))
    }
    /// Makes the integer for the neighbours that were found last.
    fn finish(&mut self, group: &mut Group, out: &mut List<Sym>, count: &mut u32) {
        let g = core::mem::take(group);
        let Some(&(first, _)) = g.fields.first() else {
            return;
        };
        let scalar = match g.width {
            8 => Scalar::U8,
            16 => Scalar::U16,
            32 => Scalar::U32,
            _ => Scalar::U64,
        };
        let name = text!("$bit_field_backing_{count}");
        *count += 1;
        let data = self.syms[first];
        let name = self.names.add(&name);
        // It is no child of the struct, so that no name can mean it.
        let within = self.syms.push(SymData {
            kind: Kind::Field,
            name,
            flags: data.flags & flag::LIBRARY | flag::MADE,
            ..data
        });
        self.types
            .insert(within, Fact::Done(TermId::scalar(scalar)));
        out.push(within);
        let mut at = match self.packing {
            Packing::MsvcFromTop => g.width,
            _ => 0,
        };
        for (field, width) in g.fields {
            let start = match self.packing {
                Packing::MsvcFromTop => {
                    at -= width;
                    at
                }
                _ => {
                    at += width;
                    at - width
                }
            };
            let bits = Bits {
                within,
                start,
                width,
            };
            self.bits.insert(field, bits);
        }
    }
    /// Reports a number of bits at something that is no field of a struct. Upstream takes the number and forgets it.
    pub(crate) fn refuse_bits(&mut self, ast: &Ast, d: DeclId) {
        for m in ast.mods(d) {
            if m.kind != ModKind::BitField {
                continue;
            }
            let help = "only fields of a struct that are not 'static' can have one";
            self.diags
                .push(Diag::unsupported(m.span, "a number of bits here", help));
        }
    }
    /// Whether an integer type has negative numbers.
    pub fn is_signed(&self, t: TermId) -> bool {
        t.as_scalar().is_some_and(Scalar::is_signed)
    }
    /// Reports what cannot be written at a field of some bits.
    pub(crate) fn check_bits(&mut self, s: Sym) -> Res<()> {
        let ast = self.ast_of(s);
        let d = self.syms[s].decl;
        for m in ast.mods(d) {
            let word: Text = match m.kind {
                ModKind::Word(Word::Const) => Text::from("'const'"),
                ModKind::Semantic | ModKind::Register | ModKind::PackOffset => {
                    Text::from("a semantic or a register")
                }
                _ => continue,
            };
            let what = text!("{word} is not allowed at a field of some bits");
            self.diags
                .push(Diag::error(31201, m.span, what).help("remove it"));
        }
        if let Some(e) = ast.decls[d].init {
            // Upstream takes such a value and forgets it.
            self.diags.push(Diag::unsupported(
                ast.expr_spans[e],
                "an initial value for a field of some bits",
                "set the field in a constructor, or where the value is made",
            ));
        }
        self.fields_of(self.syms[s].parent)?;
        Ok(())
    }
}

impl Fx<'_> {
    /// Tells somebody who gives too many values for a struct that some of its fields take none.
    pub(crate) fn hint_at_bits(&mut self, d: Diag, ty: TermId) -> Res<Diag> {
        let Some((sym, _)) = self.w.head(ty) else {
            return Ok(d);
        };
        let has_bits = self
            .w
            .children_of(sym)
            .iter()
            .any(|&m| self.w.kind(m) == Kind::Bits);
        Ok(match has_bits {
            true => d.help("fields of some bits start with zero and can only be assigned by name"),
            false => d,
        })
    }
}
