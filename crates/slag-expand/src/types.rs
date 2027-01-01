//! Types and constants of the source language as those of the expanded program.
//!
//! Enums become their integers, optionals and tuples become structs, and a vector of one component becomes a scalar.
//! What a library type is stands in its `[__magic]` attribute.

use crate::Expansion;
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::*;
use slag_sema::{Kind, Res, SymData, World};

/// A struct whose fields have not been looked up yet. Its number is known, so that types can refer to each other.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenStruct {
    id: StructId,
    term: TermId,
    /// How many structs led to this one, each by the type of a field.
    depth: u32,
    /// The place that led to it, and the struct of the program in which that is a field.
    at: Span,
    holder: Option<Sym>,
    /// Its fields are being looked up. A length among them can ask for the size of other structs, which need their fields first.
    is_busy: bool,
}

/// The longest cooperative vector. Targets without them, and loads from buffers, write an instruction for each element.
pub(crate) const MAX_COOP: u32 = 1 << 14;

/// How many structs may point to each other. Those that contain each other are limited by the checker.
const MAX_POINTED: u32 = 512;

/// Whether devices with `SPV_NV_bindless_texture` have a number of their own for each such resource.
pub(crate) fn has_number(t: Type) -> bool {
    match t {
        Type::Texture(t) => t.shape != TexShape::Subpass,
        t => matches!(t, Type::Sampler { .. }),
    }
}

impl Expansion {
    /// What the target has that reads the memory of the program.
    ///
    /// The host fills it for the code of that target, also when the program only runs in the place of the code.
    fn reader(&self) -> &Need {
        let target = &self.program.target;
        target.stands_for.as_ref().unwrap_or(&target.has)
    }
    /// Reports something about the place that is being expanded.
    pub(crate) fn unsupported(
        &mut self,
        w: &mut World,
        what: impl core::fmt::Display,
        help: impl Into<Text>,
    ) {
        w.diags.push(Diag::unsupported(self.at, what, help));
    }
    /// Reports a coherent resource that only a number names, because no target can say it of what the number finds.
    pub(crate) fn check_coherent(&mut self, w: &mut World, coherent: bool, ty: TermId) -> Res<()> {
        // Memory of Metal has the resource itself.
        let is_metal = || self.reader().only_target() == Cap::find("metal");
        if coherent && !is_metal() && w.holds_handle(ty)? {
            w.diags.push(Diag::unsupported(
                self.at,
                "coherent resources that a handle names",
                "declare the resource itself as 'globallycoherent', without a handle",
            ));
        }
        Ok(())
    }
    /// Reports that generic code has made too large a type here, as a function does that calls itself for a larger type.
    ///
    /// Everything that is made from it has the same mistake, and the world may have stored some of that.
    pub(crate) fn check_height(&mut self, w: &mut World) {
        if w.terms.take_too_high() && !core::mem::replace(&mut self.is_too_high, true) {
            let most = Terms::MAX_HEIGHT;
            w.report_once(
                Diag::error(
                    55207,
                    self.at,
                    "this leads to larger and larger types, and so on without an end",
                )
                .help(text!("types may lie in each other {most} levels deep")),
            );
        }
        if w.terms.take_too_long() && !core::mem::replace(&mut self.is_too_long, true) {
            w.report_once(slag_sema::too_long(self.at));
        }
    }
    pub(crate) fn void(&mut self) -> TypeId {
        self.module.types.add(Type::Void)
    }
    /// The number that a generic argument stands for.
    pub(crate) fn number(&mut self, w: &mut World, t: Option<TermId>) -> Res<i64> {
        let known = match t {
            Some(t) => match w.terms.as_int(t) {
                None => self.measured(w, t, 0)?.and_then(|t| w.terms.as_int(t)),
                n => n,
            },
            None => None,
        };
        Ok(match known {
            Some(n) => n,
            None => {
                if let Some(t) = t.filter(|&t| w.terms.is_specialized(t)) {
                    self.report_late(w, t);
                    return Ok(1);
                }
                let calc = t.filter(|&t| {
                    matches!(w.terms.get(t), Term::Calc { .. }) && !w.terms.has_params(t)
                });
                match calc {
                    // Everything in it is known, and still there is no value that all targets agree on.
                    Some(t) => self.report_number(w, t),
                    None if t.is_some_and(|t| t.is_error()) => self.leave_out(),
                    None => self.unsupported(
                        w,
                        "a type that depends on a value which is not known here",
                        "write the value as a number or a 'static const'",
                    ),
                }
                1
            }
        })
    }
    /// The scalar type `t`, of which the type `whole` has several.
    fn scalar_of(&mut self, w: &mut World, whole: TermId, t: TermId) -> Res<Scalar> {
        let id = self.ty(w, t)?;
        if let Type::Scalar(s) = self.module.types.get(id) {
            return Ok(s);
        }
        self.refuse_elements(w, whole, t)?;
        Ok(Scalar::I32)
    }
    /// The type of what a function gives, or of what a pointer leads to. Only these can be nothing at all.
    pub(crate) fn ty_or_void(&mut self, w: &mut World, t: TermId) -> Res<TypeId> {
        match w.norm(t)? {
            TermId::VOID => Ok(self.void()),
            t => self.ty(w, t),
        }
    }
    /// The type for a term without parameters. Pointers to places of an unknown kind point to local variables.
    pub(crate) fn ty(&mut self, w: &mut World, t: TermId) -> Res<TypeId> {
        if let Some(&id) = self.types.get(&t) {
            return Ok(id);
        }
        let n = w.norm(t)?;
        self.check_height(w);
        if let Some(ty) = self.dynamic_type(w, n)? {
            let id = self.module.types.add(ty);
            self.types.insert(t, id);
            return Ok(id);
        }
        let ty = match w.terms.get(n) {
            Term::Scalar(s) => Type::Scalar(s),
            // An address has 64 bits on every target.
            Term::AddressNumber { is_signed: true } => Type::Scalar(Scalar::I64),
            Term::AddressNumber { is_signed: false } => Type::Scalar(Scalar::U64),
            Term::String => {
                self.has_text_addresses = self.is_for_cpu();
                Type::String
            }
            Term::Void | Term::NoneType => Type::Struct(self.silent(w, Origin::Same)),
            Term::NullType => Type::Struct(self.silent(w, Origin::Null)),
            // Which function a value stands for is known without the value.
            Term::Func { .. } => Type::Struct(self.silent(w, Origin::Function)),
            Term::Norm { ty, .. } => {
                let id = self.ty(w, ty)?;
                self.module.types.get(id)
            }
            Term::Mode { ty, .. } => Type::Ptr {
                to: self.ty(w, ty)?,
                space: Space::Local,
            },
            Term::Ref { sym, args } => self.declared(w, n, sym, args)?,
            Term::Pack(_) => {
                let tuple = w.library_type("tuple", |k| k.tuple);
                let t = w.terms.reference(tuple, &[n]);
                let id = self.ty(w, t)?;
                self.module.types.get(id)
            }
            Term::Error => {
                self.leave_out();
                Type::Void
            }
            _ => {
                let name = w.show(n);
                self.unsupported(
                    w,
                    text!("a value of type '{name}'"),
                    "keep its values in a struct",
                );
                Type::Void
            }
        };
        let id = self.module.types.add(ty);
        self.types.insert(t, id);
        Ok(id)
    }
    fn declared(&mut self, w: &mut World, t: TermId, sym: Sym, args: ListId) -> Res<Type> {
        let a = List::from(w.terms.list(args));
        let arg = |i: usize| a.get(i).copied().unwrap_or(TermId::ERROR);
        let magic = match w.magic.get(&sym) {
            Some(&m) => Text::from(w.name(m)),
            None => Text::new(),
        };
        let mut words = magic.split(' ');
        let kind = words.next().unwrap_or("");
        let detail = words.next().unwrap_or("");
        // Everywhere but on a CPU these are the same as buffers with a length.
        if words.next() == Some("bare") {
            let (elem, rules) = match kind {
                "structured" => (Some(self.ty(w, arg(0))?), self.rules(w, arg(1))),
                _ => (None, Rules::Target),
            };
            if let Some(address) = self.bare_buffer(w, elem, rules) {
                return Ok(address);
            }
        }
        // Null says that there is no value, so an optional of a pointer is the pointer itself, also for the host.
        // Around another optional there has to be a flag, because null says that the inner one has no value.
        if kind == "optional" && w.optional_content(arg(0)).is_none() {
            let value = self.ty(w, arg(0))?;
            if matches!(self.module.types.get(value), Type::Ptr { .. }) {
                self.optionals.insert(value, t);
                return Ok(self.module.types.get(value));
            }
        }
        let access = Access::ALL
            .into_iter()
            .find(|x| x.name() == detail)
            .unwrap_or(Access::Read);
        Ok(match kind {
            "vector" => {
                let len = self.number(w, a.get(1).copied())?;
                let elem = self.ty(w, arg(0))?;
                if len == 1 && !matches!(self.module.types.get(elem), Type::Scalar(_)) {
                    // One of anything is the thing itself.
                    self.has_singles = true;
                    return Ok(self.module.types.get(elem));
                }
                let scalar = self.scalar_of(w, t, arg(0))?;
                match len {
                    0 => {
                        self.has_no_vectors = true;
                        Type::Array {
                            elem,
                            len: 0,
                            stride: 0,
                        }
                    }
                    1 => Type::Scalar(scalar),
                    n @ 2..=4 => Type::Vector(scalar, n as u8),
                    n => {
                        self.refuse_width(w, t, n)?;
                        Type::Scalar(scalar)
                    }
                }
            }
            "matrix" => {
                let scalar = self.scalar_of(w, t, arg(0))?;
                let rows = self.number(w, a.get(1).copied())?;
                let cols = self.number(w, a.get(2).copied())?;
                if !self.check_sides(w, t, [rows, cols])? {
                    return Ok(Type::Scalar(scalar));
                }
                Type::Matrix {
                    scalar,
                    rows: rows as u8,
                    cols: cols as u8,
                    major: match self.number(w, a.get(3).copied())? {
                        1 => Major::Row,
                        2 => Major::Column,
                        _ => self.major,
                    },
                }
            }
            "coopvec" => {
                let scalar = self.scalar_of(w, t, arg(0))?;
                let len = self.number(w, a.get(1).copied())?;
                Type::CoopVec {
                    scalar,
                    len: self.coop_length(w, len),
                }
            }
            "coopmat" => {
                let scalar = self.scalar_of(w, t, arg(0))?;
                self.matrix_type(w, scalar, &a)?
            }
            "tensor_layout" => self.layout_type(w, &a)?,
            "tensor_view" => self.view_type(w, &a)?,
            "array" => {
                let elem = self.ty(w, arg(0))?;
                if arg(1) == TermId::UNSIZED {
                    return Ok(Type::RuntimeArray { elem, stride: 0 });
                }
                if w.terms.is_specialized(arg(1)) {
                    return Ok(Type::LateArray {
                        elem,
                        len: self.late_length(w, arg(1))?,
                        stride: 0,
                    });
                }
                let len = self.number(w, a.get(1).copied())?;
                Type::Array {
                    elem,
                    len: u32::try_from(len).unwrap_or(0),
                    stride: 0,
                }
            }
            "ptr" => Type::Ptr {
                to: self.ty_or_void(w, arg(0))?,
                // The number is that of `AddressSpace.GroupShared`.
                space: match self.number(w, a.get(2).copied())? {
                    3 => Space::Shared,
                    _ => self.device_memory(w, arg(3)),
                },
            },
            "cbuffer" | "tbuffer" => Type::ConstantBuffer {
                elem: self.ty(w, arg(0))?,
                rules: self.rules(w, arg(1)),
            },
            "block" => Type::ParameterBlock {
                elem: self.ty(w, arg(0))?,
                rules: self.rules(w, arg(1)),
            },
            "structured" => Type::StructuredBuffer {
                elem: self.ty(w, arg(0))?,
                access,
                rules: self.rules(w, arg(1)),
                single: false,
            },
            "storage" => Type::StructuredBuffer {
                elem: self.ty(w, arg(0))?,
                access: crate::entry::access_of_block(w, arg(0)),
                rules: self.rules(w, arg(1)),
                single: true,
            },
            "bytes" => Type::ByteBuffer { access },
            "patch" => {
                let elem = self.ty(w, arg(0))?;
                let len = self.number(w, a.get(1).copied())?;
                Type::Array {
                    elem,
                    len: self.points(w, t, len)?,
                    stride: 0,
                }
            }
            "outlet" => {
                let kind = Outlet::from_name(detail).unwrap_or(Outlet::Points);
                let mut of = self.ty(w, arg(0))?;
                if !kind.is_stream() {
                    let len = self.number(w, a.get(1).copied())? as u32;
                    of = self.module.types.array(of, len);
                }
                Type::Outlet { of, kind }
            }
            "node" => match NodeKind::from_name(detail) {
                Some(kind) if kind.is_empty() => Type::Node {
                    of: self.void(),
                    kind,
                },
                Some(kind) => Type::Node {
                    of: self.ty(w, arg(0))?,
                    kind,
                },
                None => Type::Void,
            },
            "sampler" => Type::Sampler {
                compare: detail == "compare",
            },
            "accel" => Type::AccelerationStructure,
            "hit_object" => Type::HitObject,
            "ray_query" => Type::RayQuery {
                flags: self.number(w, a.first().copied())? as u32,
            },
            "texture" => Type::Texture(self.texture(w, &a)?),
            "subpass" => Type::Texture(Texture {
                shape: TexShape::Subpass,
                array: false,
                multisample: self.number(w, a.get(1).copied())? != 0,
                samples: 0,
                depth: false,
                combined: false,
                access: Access::Read,
                elem: self.ty(w, a.first().copied().unwrap_or(TermId::ERROR))?,
                format: Format::UNKNOWN,
                norm: None,
            }),
            "stored" => {
                let named = |s: &Scalar| s.name() == detail;
                let found = Scalar::STORED.into_iter().find(named);
                Type::Scalar(found.unwrap_or(Scalar::BFloat16))
            }
            // What a condition leaves out is there, but holds nothing.
            "conditional" => match self.number(w, a.get(1).copied())? {
                0 => Type::Struct(self.silent(w, Origin::Same)),
                _ => {
                    let id = self.ty(w, arg(0))?;
                    self.module.types.get(id)
                }
            },
            // The context of a function that is known now.
            "context_of" => {
                let at = self.at.start;
                match self.derivatives(w).split(arg(0), at)? {
                    Some(s) => {
                        let id = self.ty(w, s.context)?;
                        self.module.types.get(id)
                    }
                    None => Type::Void,
                }
            }
            "dynamic" => Type::Untyped {
                sampler: self.number(w, a.first().copied())? == 1,
            },
            // The host names a resource by two numbers. Only the library knows what they mean.
            // Memory of Metal has the resource itself.
            "descriptor" => {
                self.uses_target = true;
                if self.reader().only_target() == Cap::find("metal") {
                    let id = self.ty(w, arg(0))?;
                    return Ok(self.module.types.get(id));
                }
                let is_native = Cap::find("spvBindlessTextureNV");
                if is_native.is_some_and(|c| self.reader().mentions(c)) {
                    let id = self.ty(w, arg(0))?;
                    if has_number(self.module.types.get(id)) {
                        return Ok(Type::Scalar(Scalar::U64));
                    }
                }
                Type::Vector(Scalar::U32, 2)
            }
            // The place matters, not the type: atomic operations take its address.
            "atomic" => {
                let id = self.ty(w, arg(0))?;
                self.module.types.get(id)
            }
            _ => match w.kind(sym) {
                _ if let Some(n) = w.as_number(sym) => Type::Scalar(n),
                Kind::Enum => {
                    let tag = w.tag_type(sym)?;
                    Type::Scalar(self.scalar_of(w, tag, tag)?)
                }
                Kind::Struct | Kind::Block => Type::Struct(self.struct_of(w, t)?),
                // A value of a class is the address of the object.
                Kind::Class => {
                    let id = self.struct_of(w, t)?;
                    self.check_objects(w, sym);
                    let object = Type::Struct(id);
                    Type::Ptr {
                        to: self.module.types.add(object),
                        space: Space::Device,
                    }
                }
                _ => {
                    let name = w.show(t);
                    self.unsupported(
                        w,
                        text!("a value of type '{name}'"),
                        "keep its values in a struct",
                    );
                    Type::Void
                }
            },
        })
    }
    /// The length of a cooperative vector, which has at least one element.
    fn coop_length(&mut self, w: &mut World, len: i64) -> u32 {
        match u32::try_from(len) {
            Ok(n @ 1..=MAX_COOP) => n,
            _ => {
                self.unsupported(
                    w,
                    text!("a cooperative vector of {len} elements"),
                    text!("write a number from 1 to {MAX_COOP}"),
                );
                1
            }
        }
    }
    pub(crate) fn rules(&mut self, w: &World, t: TermId) -> Rules {
        let magic = match w.terms.get(t) {
            Term::Ref { sym, .. } => w.magic.get(&sym).map_or("", |&m| w.name(m)),
            _ => "",
        };
        let name = match magic.strip_prefix("rules ") {
            Some("glsl") if self.program.target.platform.lang.is_khronos() => "std140",
            Some(name) => name,
            None => "target",
        };
        // `glsl` is no name of rules, so it means those of the target elsewhere.
        Rules::ALL
            .into_iter()
            .find(|r| r.name() == name)
            .unwrap_or_default()
    }
    /// The arguments are those of the library's `_Texture`:
    /// element, shape, whether it is an array, whether it is multisampled, samples, access, whether it compares, whether it has a sampler, format.
    fn texture(&mut self, w: &mut World, a: &[TermId]) -> Res<Texture> {
        let arg = |i: usize| a.get(i).copied();
        let shape = match arg(1).map(|t| w.terms.get(t)) {
            Some(Term::Ref { sym, .. }) => w.magic.get(&sym).map_or("", |&m| w.name(m)),
            _ => "",
        };
        let shape = TexShape::ALL
            .into_iter()
            .find(|s| shape.strip_prefix("shape ") == Some(s.name()))
            .unwrap_or(TexShape::D2);
        let elem = self.ty(w, arg(0).unwrap_or(TermId::ERROR))?;
        // The numbers of `access` and `format` are those of upstream's library.
        let access = match self.number(w, arg(5))? {
            0 => Access::Read,
            1 => Access::ReadWrite,
            2 => Access::Write,
            3 => Access::Ordered,
            _ => {
                // What it notes is the type of its elements in the source.
                let kind = match arg(0).map(|t| w.terms.get(t)) {
                    Some(Term::Ref { sym, .. }) => w.magic.get(&sym).map_or("", |&m| w.name(m)),
                    _ => "",
                };
                if kind == "feedback min_mip" {
                    Access::MinMip
                } else {
                    Access::MipRegion
                }
            }
        };
        let source = w.norm(arg(0).unwrap_or(TermId::ERROR))?;
        let norm = match w.terms.get(source) {
            Term::Norm { signed: false, .. } => Some(Norm::Unorm),
            Term::Norm { signed: true, .. } => Some(Norm::Snorm),
            _ => None,
        };
        let mut samples = self.number(w, arg(4))? as u8;
        if samples != 0 {
            // Only HLSL has a place for it, and elsewhere such types would only look different.
            self.uses_target = true;
            if self.program.target.platform.lang != Lang::Hlsl {
                samples = 0;
            }
        }
        let elem = match access.is_feedback() {
            true => self.module.types.scalar(Scalar::F32),
            false => elem,
        };
        Ok(Texture {
            shape,
            array: self.number(w, arg(2))? != 0,
            multisample: self.number(w, arg(3))? != 0,
            samples,
            depth: self.number(w, arg(6))? == 1,
            combined: self.number(w, arg(7))? != 0,
            access,
            elem,
            format: Format(self.number(w, arg(8))? as u8),
            norm,
        })
    }

    /// The type of values that say nothing: of a function, of `nullptr`, of `none`, and of a member that a condition leaves out.
    fn silent(&mut self, w: &mut World, origin: Origin) -> StructId {
        if let Some(&s) = self.silent.get(&origin) {
            return s;
        }
        let name = w.names.add(match origin {
            Origin::Function => "Function",
            Origin::Null => "NullPtr",
            _ => "Nothing",
        });
        let note = origin.is_silent_address().then(|| {
            self.note(Note {
                origin,
                ..Note::default()
            })
        });
        let id = self.module.structs.push(StructDef {
            name,
            fields: List::new(),
            memory: None,
            outside: None,
            keeps: false,
            declared: None,
            note,
            span: slag_base::Span::NONE,
        });
        self.silent.insert(origin, id);
        id
    }
    /// The value of a type that says nothing.
    pub(crate) fn nothing(&mut self, w: &mut World) -> ConstId {
        let s = self.silent(w, Origin::Same);
        let ty = self.module.types.add(Type::Struct(s));
        self.zero(ty)
    }
    pub(crate) fn is_silent(&self, t: TypeId) -> bool {
        matches!(self.module.types.get(t), Type::Struct(s) if self.silent.values().any(|&x| x == s))
    }
    /// Whether memory has room for an address where a struct says nothing.
    pub(crate) fn is_silent_address(&self, s: StructId) -> bool {
        let note = self.module.structs[s].note;
        note.is_some_and(|n| self.module.notes[n].origin.is_silent_address())
    }
    fn struct_of(&mut self, w: &mut World, t: TermId) -> Res<StructId> {
        let key = w.type_key(t)?;
        if let Some(&id) = self.structs.get(&key) {
            return Ok(id);
        }
        // This can stop, so nothing may have been stored before.
        let is_endless = w.is_endless(t)?;
        let is_result = matches!(w.terms.get(t), Term::Ref { sym, .. }
            if w.magic.get(&sym).is_some_and(|&m| w.name(m) == "result"));
        let mut attrs = List::new();
        let mut outside = None;
        let (plain, span, block, declared) = match w.terms.get(t) {
            Term::Ref { sym, .. } => {
                let block = (w.kind(sym) == Kind::Block).then_some(sym);
                if w.kind(sym) == Kind::Struct {
                    attrs = w.own_attributes(sym, w.syms[sym].decl)?;
                    if w.speaks_of_targets(sym) {
                        self.uses_target = true;
                        outside = w.outside_of(sym, &self.program.target.has)?;
                    }
                }
                let span = w.syms[sym].span;
                let declared = (!span.is_unknown()).then_some(DeclId(sym.0));
                (Text::from(w.sym_name(sym)), span, block, declared)
            }
            _ => (Text::new(), slag_base::Span::NONE, None, None),
        };
        // No program can write the first two types, so the code has names that say what they are.
        let name = match block {
            _ if is_result => Text::from("ResultType"),
            Some(s) => text!("SLANG_ParameterGroup_{}", w.block_name(s)),
            None => w.code_name_of_type(t)?,
        };
        let name = w.names.add(&name);
        // The host sees a type without its generic arguments, as upstream names it, and what a buffer without a variable holds as a struct without a name.
        let has_arguments =
            matches!(w.terms.get(t), Term::Ref { args, .. } if args != ListId::EMPTY);
        let shown = match block {
            Some(s) if w.is_open_block(s) => Some(Text::new()),
            None if has_arguments || w.names.get(name) != &*plain => Some(plain.clone()),
            _ => None,
        };
        let keeps = matches!(w.terms.get(t), Term::Ref { sym, .. }
            if w.magic.get(&sym).is_some_and(|&m| w.name(m) == "context"));
        let origin = match w.optional_content(t) {
            Some(_) => Origin::Optional,
            None => Origin::Same,
        };
        let note = (shown.is_some() || !attrs.is_empty()).then(|| {
            self.note(Note {
                name: shown.map(|name| w.names.add(&name)),
                origin,
                attrs,
                ..Note::default()
            })
        });
        let id = self.module.structs.push(StructDef {
            name,
            fields: List::new(),
            memory: None,
            outside: outside.map(slag_base::Shared::new),
            keeps,
            declared,
            note,
            span,
        });
        self.structs.insert(key, id);
        if origin == Origin::Optional {
            let ty = self.module.types.add(Type::Struct(id));
            self.optionals.insert(ty, t);
        }
        let depth = self.struct_depth + 1;
        if depth == MAX_POINTED {
            w.diags.push(
                Diag::error(
                    55207,
                    self.at,
                    text!("this leads from '{plain}' to '{plain}' with other generic arguments, and so on without an end"),
                )
                .help(text!("structs may point to each other {MAX_POINTED} levels deep")),
            );
        } else if !is_endless {
            self.open_structs.push(OpenStruct {
                id,
                term: t,
                depth,
                at: self.at,
                holder: self.holder,
                is_busy: false,
            });
        }
        Ok(id)
    }
    /// Looks up the fields of all structs that have been mentioned.
    pub(crate) fn finish_structs(&mut self, w: &mut World) -> Res<()> {
        let at = self.at;
        while let Some(i) = self.open_structs.iter().rposition(|s| !s.is_busy) {
            let s = self.open_structs[i];
            self.open_structs[i].is_busy = true;
            let around = core::mem::replace(&mut self.struct_depth, s.depth);
            let owner = self.owner.replace(s.term);
            self.at = s.at;
            self.holder = match w.terms.get(s.term) {
                Term::Ref { sym, .. } if !w.comes_with_compiler(sym) => Some(sym),
                _ => s.holder,
            };
            let fields = self.fields_of(w, s.term);
            (self.struct_depth, self.owner, self.holder) = (around, owner, None);
            // A length among the fields can finish structs that stand before this one, so it has to be found again.
            let Some(i) = self.open_structs.iter().rposition(|o| o.id == s.id) else {
                continue;
            };
            // After a stop its fields have to be looked up again.
            self.open_structs[i].is_busy = false;
            self.module.structs[s.id].fields = fields?;
            self.open_structs.remove(i);
        }
        self.at = at;
        Ok(())
    }
    /// How many structs need to know something before their fields are known.
    pub(crate) fn waiting_structs(&self) -> usize {
        self.open_structs.iter().filter(|s| s.is_busy).count()
    }
    pub(crate) fn is_open(&self, s: StructId) -> bool {
        self.open_structs.iter().any(|o| o.id == s)
    }
    /// What the host has to know about a part that no declaration describes.
    fn note_of_part(&mut self, w: &mut World, t: TermId, name: Option<Name>) -> Option<NoteId> {
        let origin = self.origin_of(w, t);
        let is_empty = origin == Origin::Same && name.is_none();
        (!is_empty).then(|| {
            self.note(Note {
                name,
                origin,
                ..Note::default()
            })
        })
    }
    fn fields_of(&mut self, w: &mut World, t: TermId) -> Res<List<Field>> {
        let mut out: List<Field> = List::new();
        let Term::Ref { sym, args } = w.terms.get(t) else {
            return Ok(out);
        };
        let magic = w.magic.get(&sym).map_or("", |&m| w.name(m));
        match magic {
            "optional" => {
                let value = w.terms.list(args)[0];
                let ty = self.ty(w, value)?;
                let has = self.module.types.scalar(Scalar::Bool);
                out.push(Field {
                    note: self.note_of_part(w, value, None),
                    ..Field::new(w.names.add("value"), ty)
                });
                out.push(Field::new(w.names.add("hasValue"), has));
                return Ok(out);
            }
            // Its fields have these places whatever the types are, because functions are lowered before the types are known.
            "result" => {
                let [value, error] = [0, 1].map(|i| w.terms.list(args)[i]);
                let failed = self.module.types.scalar(Scalar::Bool);
                let (value, error) = (self.ty(w, value)?, self.ty(w, error)?);
                out.push(Field::new(w.names.add("tag"), failed));
                out.push(Field::new(w.names.add("value"), value));
                out.push(Field::new(w.names.add("error"), error));
                return Ok(out);
            }
            "tuple" | "context" => {
                let items = match w.terms.list(args).first().map(|&t| w.terms.get(t)) {
                    Some(Term::Pack(items)) => List::from(w.terms.list(items)),
                    _ => List::new(),
                };
                let unnamed = w.names.add("");
                for (i, t) in items.into_iter().enumerate() {
                    // `void` has no size, but its place among the others counts.
                    let ty = self.ty(w, t)?;
                    out.push(Field {
                        note: self.note_of_part(w, t, Some(unnamed)),
                        ..Field::new(w.names.add(&text!("value{i}")), ty)
                    });
                }
                return Ok(out);
            }
            _ => {}
        }
        if let Some(b) = w.struct_base(sym)? {
            let base = w.type_of(b)?;
            let base = w.fill(base, args)?;
            let ty = self.ty(w, base)?;
            let name = w.names.add("$base");
            out.push(Field {
                note: Some(self.note(Note {
                    name: Some(name),
                    ..Note::default()
                })),
                ..Field::new(name, ty)
            });
        }
        let is_ours = w.comes_with_compiler(sym);
        for f in w.fields_of(sym)? {
            let written = w.type_of(f)?;
            let ty = w.fill(written, args)?;
            let SymData {
                name, span, decl, ..
            } = w.syms[f];
            // Nobody can change a struct that comes with slag, so its mistakes belong to what led to it.
            if !is_ours {
                self.at = span;
            }
            let loc = span.start;
            let note = self.note_of(w, f, ty)?;
            let (coherent, memory_words) = w.memory_of(f, decl);
            let native = match w.speaks_of_targets(f) {
                true => {
                    self.uses_target = true;
                    w.native_name(f, &self.program.target.has)?
                }
                false => None,
            };
            self.check_coherent(w, coherent, ty)?;
            let ty = self.ty(w, ty)?;
            out.push(Field {
                io: w.io_of(f, decl),
                format: self.format_of(w, w.named_format(f, decl), written, ty),
                coherent,
                memory_words,
                access: w.payload_access(f),
                native,
                note,
                made: loc.is_unknown(),
                loc,
                ..Field::new(name, ty)
            });
        }
        // A field without a location is only a mistake beside one that has it, and then a message has to find both.
        let is_located = |f: &Field| {
            let note = f.note.map(|n| &self.module.notes[n]);
            note.is_some_and(|n| n.places.iter().any(|p| matches!(p.at, At::Location(_))))
        };
        if out.iter().any(is_located) {
            let own = out.len() - w.fields_of(sym)?.len();
            for (f, s) in out[own..].iter_mut().zip(w.fields_of(sym)?) {
                if f.note.is_none() {
                    f.note = Some(self.note(Note {
                        span: w.syms[s].span,
                        ..Note::default()
                    }));
                }
            }
        }
        Ok(out)
    }

    /// The constant for a term, or `None` for one that is no constant.
    pub(crate) fn constant(&mut self, w: &mut World, t: TermId) -> Res<Option<ConstId>> {
        let t = w.norm(t)?;
        Ok(Some(match w.terms.get(t) {
            Term::Value { ty, bits } => {
                let s = self.scalar_of(w, ty, ty)?;
                self.module.consts.add(Const::Scalar(s, bits))
            }
            Term::Calc {
                op: op @ (Calc::Target | Calc::Stage | Calc::Demand),
                args,
                ..
            } => {
                let n = self.choose(w, op, args);
                self.module.consts.add(Const::Scalar(Scalar::I32, n as u64))
            }
            Term::Calc { .. } if w.terms.is_specialized(t) => return self.late_constant(w, t),
            Term::Calc { .. } => {
                self.note_disputed(w, t);
                match self.measure(w, t, true, 0)? {
                    Some(t) => return self.constant(w, t),
                    None => return Ok(None),
                }
            }
            Term::Text(name) => self.module.consts.add(Const::String(name)),
            Term::Pack(items) => {
                let mut types = List::new();
                let mut parts = List::new();
                for t in List::from(w.terms.list(items)) {
                    let Some(ty) = w.terms.type_of_value(t) else {
                        return Ok(None);
                    };
                    let Some(c) = self.constant(w, t)? else {
                        return Ok(None);
                    };
                    types.push(ty);
                    parts.push(c);
                }
                let ty = w.terms.pack_type(&types);
                let ty = self.ty(w, ty)?;
                self.composite(ty, parts)
            }
            Term::Void => self.nothing(w),
            Term::Composite { ty, items } => {
                let ty = self.ty(w, ty)?;
                let items = List::from(w.terms.list(items));
                if items.is_empty() {
                    return Ok(Some(self.zero(ty)));
                }
                let mut parts = List::new();
                for t in items {
                    match self.constant(w, t)? {
                        Some(c) => parts.push(c),
                        None => return Ok(None),
                    }
                }
                self.composite(ty, parts)
            }
            Term::Ref { sym, .. } if matches!(w.kind(sym), Kind::Global | Kind::Block) => {
                let g = self.global(w, t)?;
                self.module.consts.add(Const::Global(g))
            }
            Term::Error => {
                self.leave_out();
                let v = self.void();
                self.module.consts.add(Const::Undef(v))
            }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn zero(&mut self, ty: TypeId) -> ConstId {
        let c = match self.module.types.get(ty) {
            Type::Scalar(s) => Const::Scalar(s, 0),
            _ => Const::Zero(ty),
        };
        self.module.consts.add(c)
    }
    /// A constant from its parts. Something with a single part that is no composite is this part.
    pub(crate) fn composite(&mut self, ty: TypeId, parts: List<ConstId>) -> ConstId {
        if matches!(self.module.types.get(ty), Type::Scalar(_)) {
            return parts[0];
        }
        self.module.consts.add(Const::Composite(ty, parts))
    }
    pub(crate) fn note(&mut self, n: Note) -> NoteId {
        self.module.notes.push(n)
    }
    /// The name of a declaration in the code.
    pub(crate) fn code_name(&self, w: &mut World, s: Sym) -> Res<Name> {
        let name = w.code_name(s)?;
        Ok(w.names.add(&name))
    }
}
