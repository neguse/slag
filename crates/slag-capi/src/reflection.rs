//! The reflection as structs that point to each other.

use crate::result::Arena;
use crate::types::*;
use core::mem::size_of;
use core::ptr;
use slag::Reflected;
use slag::base::{Id, Name};
use slag::ir::{Attr, AttrArg, BindClass, Choice, Major, Scalar, Stage, TexShape, Type};
use slag::layout::reflect::{Entry, Reflection};
use slag::layout::{
    Class, EntryLayout, LayoutId, Offset, Scope, Shape, Size, TypeLayout, VarLayout,
};

pub fn make(r: &Reflected, arena: &mut Arena) -> *const slag_reflection {
    let layouts = &r.reflection.layouts;
    let types = arena.room::<slag_type>(layouts.types.len());
    let mut m = Maker {
        r: &r.reflection,
        reflected: r,
        arena,
        types,
    };
    for (id, t) in layouts.types.iter() {
        let made = m.type_(t);
        unsafe { types.add(id.index()).write(made) };
    }
    let entries: Vec<_> = r
        .reflection
        .entries
        .iter()
        .map(|(id, e)| m.entry(e, &layouts.entries[id]))
        .collect();
    let texts: Vec<_> = r
        .reflection
        .hashed
        .iter()
        .map(|h| slag_hashed {
            text: m.name(h.text),
            hash: h.hash,
        })
        .collect();
    let made = slag_reflection {
        size: size_of::<slag_reflection>(),
        scope: m.scope(&layouts.scope),
        entries: m.arena.list(&entries),
        entry_count: entries.len(),
        texts: m.arena.list(&texts),
        text_count: texts.len(),
        bindless_set: layouts.bindless_set.unwrap_or(SLAG_ALL_SETS),
    };
    m.arena.one(made)
}

struct Maker<'a> {
    r: &'a Reflection,
    reflected: &'a Reflected,
    arena: &'a mut Arena,
    /// One for each layout.
    types: *mut slag_type,
}

fn amount(s: Size) -> u64 {
    s.finite().unwrap_or(SLAG_UNBOUNDED)
}

fn space(c: Class) -> slag_space {
    match c {
        Class::Bytes => SLAG_SPACE_BYTES,
        Class::Bind(b) => bind(b),
        Class::Set => SLAG_SPACE_SET,
        Class::SetBase => SLAG_SPACE_FIRST_SET,
        Class::Input => SLAG_SPACE_INPUT,
        Class::Output => SLAG_SPACE_OUTPUT,
        Class::Specialization => SLAG_SPACE_SPECIALIZATION_CONSTANT,
        Class::Slot => SLAG_SPACE_METAL_ARGUMENT,
        Class::RayPayload => SLAG_SPACE_RAY_PAYLOAD,
        Class::HitAttribute => SLAG_SPACE_HIT_ATTRIBUTE,
        Class::CallablePayload => SLAG_SPACE_CALLABLE_PAYLOAD,
        Class::ObjectType => SLAG_SPACE_INTERFACE_TYPE,
        Class::Object => SLAG_SPACE_INTERFACE_VALUE,
    }
}

fn bind(b: BindClass) -> slag_space {
    match b {
        BindClass::Descriptor => SLAG_SPACE_DESCRIPTOR,
        BindClass::ConstantRegister => SLAG_SPACE_B_REGISTER,
        BindClass::ResourceRegister => SLAG_SPACE_T_REGISTER,
        BindClass::UnorderedRegister => SLAG_SPACE_U_REGISTER,
        BindClass::SamplerRegister => SLAG_SPACE_S_REGISTER,
        BindClass::MetalBuffer => SLAG_SPACE_METAL_BUFFER,
        BindClass::MetalTexture => SLAG_SPACE_METAL_TEXTURE,
        BindClass::MetalSampler => SLAG_SPACE_METAL_SAMPLER,
        BindClass::PushConstant => SLAG_SPACE_PUSH_CONSTANT,
        BindClass::ShaderRecord => SLAG_SPACE_SHADER_RECORD,
        BindClass::InputAttachment => SLAG_SPACE_INPUT_ATTACHMENT,
    }
}

/// The position in a list whose order is that of the numbers in the header.
fn number<T: PartialEq>(all: &[T], one: T) -> u32 {
    all.iter().position(|x| *x == one).unwrap_or(0) as u32
}

fn scalar(s: Scalar) -> slag_scalar {
    slag_scalar(number(&Scalar::ALL, s) + 1)
}

fn stage(s: Stage) -> slag_stage {
    slag_stage(number(Stage::ALL, s) + 1)
}

impl Maker<'_> {
    fn name(&mut self, n: Name) -> slag_str {
        self.arena.text(self.reflected.names.get(n))
    }
    fn optional(&mut self, n: Option<Name>) -> slag_str {
        self.name(n.unwrap_or(Name::NONE))
    }
    fn layout(&self, id: LayoutId) -> *const slag_type {
        unsafe { self.types.add(id.index()) }
    }
    fn attributes(&mut self, all: &[Attr]) -> *const slag_attribute {
        let mut made = Vec::new();
        for a in all {
            let mut arguments = Vec::new();
            for arg in a.args.iter() {
                let mut to = slag_argument {
                    kind: SLAG_ARGUMENT_OTHER,
                    integer: 0,
                    number: 0.0,
                    text: self.arena.text(""),
                };
                match *arg {
                    AttrArg::Int(n) => (to.kind, to.integer) = (SLAG_ARGUMENT_INTEGER, n),
                    AttrArg::Float(x) => (to.kind, to.number) = (SLAG_ARGUMENT_NUMBER, x),
                    AttrArg::String(t) => (to.kind, to.text) = (SLAG_ARGUMENT_TEXT, self.name(t)),
                    AttrArg::Other => {}
                }
                arguments.push(to);
            }
            made.push(slag_attribute {
                name: self.name(a.name),
                arguments: self.arena.list(&arguments),
                argument_count: arguments.len(),
            });
        }
        self.arena.list(&made)
    }

    fn type_(&mut self, t: &TypeLayout) -> slag_type {
        let uses: Vec<_> = t
            .uses
            .iter()
            .filter(|u| !u.count.is_zero())
            .map(|u| slag_use {
                space: space(u.class),
                count: amount(u.count),
            })
            .collect();
        let empty = self.arena.text("");
        let mut out = slag_type {
            size: size_of::<slag_type>(),
            kind: SLAG_TYPE_NONE,
            name: empty,
            scalar: SLAG_SCALAR_NONE,
            rows: 0,
            columns: 0,
            matrix_order: SLAG_ROW_MAJOR,
            element: ptr::null(),
            count: 0,
            stride: 0,
            fields: ptr::null(),
            field_count: 0,
            shape: SLAG_SHAPE_NONE,
            is_array: SLAG_FALSE,
            is_multisampled: SLAG_FALSE,
            is_compared: SLAG_FALSE,
            access: SLAG_ACCESS_READ,
            uses: self.arena.list(&uses),
            use_count: uses.len(),
            alignment: t.align,
            buffer: ptr::null(),
            attributes: ptr::null(),
            attribute_count: 0,
            choices: ptr::null(),
            choice_count: 0,
        };
        if let Some(ty) = t.ty {
            self.kind(self.r.types.get(ty), &mut out);
        }
        match &t.shape {
            Shape::Leaf => {}
            Shape::Vector { stride } | Shape::Matrix { stride, .. } => out.stride = *stride,
            // The words that hold the value have no meaning for a host.
            Shape::Struct(_) if out.kind == SLAG_TYPE_INTERFACE => {}
            Shape::Struct(fields) => {
                out.kind = SLAG_TYPE_STRUCT;
                (out.fields, out.field_count) = self.variables(fields);
            }
            Shape::Array { elem, stride } => {
                out.kind = SLAG_TYPE_ARRAY;
                (out.element, out.stride) = (self.layout(*elem), *stride);
            }
            Shape::Container { own, shifted, .. } => {
                out.element = self.layout(*shifted);
                out.buffer = self.variable(own);
            }
            Shape::Buffer { elem } => {
                out.element = self.layout(*elem);
                out.stride = self.r.layouts.types[*elem].size().finite().unwrap_or(0);
            }
            Shape::Pointer(to, space) => {
                let to = self.r.layouts.pointee(*to, *space, t.origin);
                out.element = to.map_or(ptr::null(), |id| self.layout(id));
            }
            Shape::Stream { vertex } => {
                out.kind = SLAG_TYPE_STREAM;
                out.element = self.layout(*vertex);
            }
        }
        out
    }

    /// Fills in what the type says without its layout.
    fn kind(&mut self, t: Type, out: &mut slag_type) {
        out.kind = match t {
            Type::Void => SLAG_TYPE_NONE,
            Type::Scalar(_) => SLAG_TYPE_SCALAR,
            Type::Vector(..) => SLAG_TYPE_VECTOR,
            Type::Matrix { .. } => SLAG_TYPE_MATRIX,
            Type::Array { .. }
            | Type::LateArray { .. }
            | Type::RuntimeArray { .. }
            | Type::CoopVec { .. } => SLAG_TYPE_ARRAY,
            Type::Struct(_) => SLAG_TYPE_STRUCT,
            Type::Ptr { .. } => SLAG_TYPE_POINTER,
            Type::Texture(t) if t.combined => SLAG_TYPE_TEXTURE_AND_SAMPLER,
            Type::Texture(_) => SLAG_TYPE_TEXTURE,
            Type::Sampler { .. } => SLAG_TYPE_SAMPLER,
            Type::StructuredBuffer { .. } => SLAG_TYPE_STRUCTURED_BUFFER,
            Type::ByteBuffer { .. } => SLAG_TYPE_RAW_BUFFER,
            Type::ConstantBuffer { .. } => SLAG_TYPE_CONSTANT_BUFFER,
            Type::ParameterBlock { .. } => SLAG_TYPE_PARAMETER_BLOCK,
            Type::AccelerationStructure => SLAG_TYPE_ACCELERATION_STRUCTURE,
            Type::RayQuery { .. }
            | Type::HitObject
            | Type::Outlet { .. }
            | Type::Node { .. }
            | Type::String
            | Type::Untyped { .. }
            | Type::CoopMat { .. }
            | Type::TensorLayout { .. }
            | Type::TensorView { .. } => SLAG_TYPE_OTHER,
        };
        let mut numbers = |t: Type| {
            if let Some(s) = t.scalar() {
                (out.scalar, out.rows) = (scalar(s), 1);
                out.columns = t.width().unwrap_or(1);
            }
        };
        match t {
            Type::Matrix {
                rows, cols, major, ..
            } => {
                numbers(t);
                (out.rows, out.columns) = (rows as u32, cols as u32);
                out.matrix_order = match major {
                    Major::Row => SLAG_ROW_MAJOR,
                    Major::Column => SLAG_COLUMN_MAJOR,
                };
            }
            Type::Array { len, .. } | Type::CoopVec { len, .. } => out.count = len as u64,
            Type::LateArray { .. } | Type::RuntimeArray { .. } => out.count = SLAG_UNBOUNDED,
            Type::Struct(s) => {
                let s = &self.r.structs[s];
                out.name = self.optional(s.name);
                out.attributes = self.attributes(&s.attrs);
                out.attribute_count = s.attrs.len();
                if let Some(choices) = &s.choices {
                    out.kind = SLAG_TYPE_INTERFACE;
                    let made: Vec<_> = choices.iter().map(|c| self.choice(c)).collect();
                    (out.choices, out.choice_count) = (self.arena.list(&made), made.len());
                }
            }
            // The texels have no layout of their own, so their type is given here.
            Type::Texture(x) => {
                numbers(self.r.types.get(x.elem));
                out.shape = slag_shape(number(&TexShape::ALL, x.shape) + 1);
                out.is_array = slag_bool(x.array as u32);
                out.is_multisampled = slag_bool(x.multisample as u32);
                out.is_compared = slag_bool(x.depth as u32);
                out.access = slag_access(number(&slag::ir::Access::ALL, x.access));
            }
            Type::Sampler { compare } => out.is_compared = slag_bool(compare as u32),
            Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => {
                out.access = slag_access(number(&slag::ir::Access::ALL, access));
            }
            Type::RayQuery { .. } => out.name = self.arena.text("RayQuery"),
            Type::HitObject => out.name = self.arena.text("HitObject"),
            Type::String => out.name = self.arena.text("String"),
            Type::Node { kind, .. } => out.name = self.arena.text(kind.name()),
            _ => numbers(t),
        }
    }

    fn choice(&mut self, c: &Choice) -> slag_choice {
        let inside = self.r.layouts.inside(c.ty);
        slag_choice {
            name: self.name(c.name),
            number: c.number,
            r#type: inside.map_or(ptr::null(), |id| self.layout(id)),
        }
    }
    fn variable(&mut self, v: &VarLayout) -> *const slag_variable {
        let d = self.r.declaration(v.var);
        let offsets: Vec<_> = v.offsets.iter().map(offset).collect();
        let made = slag_variable {
            size: size_of::<slag_variable>(),
            name: self.optional(d.and_then(|d| d.name)),
            r#type: self.layout(self.in_bytes(v)),
            offsets: self.arena.list(&offsets),
            offset_count: offsets.len(),
            semantic: self.optional(v.semantic.map(|s| s.name)),
            semantic_index: v.semantic.map_or(0, |s| s.index),
            format: match d {
                Some(d) if d.format.is_known() => self.arena.text(d.format.name()),
                _ => self.arena.text(""),
            },
            attributes: d.map_or(ptr::null(), |d| self.attributes(&d.attrs)),
            attribute_count: d.map_or(0, |d| d.attrs.len()),
        };
        self.arena.one(made)
    }
    fn variables(&mut self, all: &[VarLayout]) -> (*const *const slag_variable, usize) {
        let made: Vec<_> = all.iter().map(|v| self.variable(v)).collect();
        (self.arena.list(&made), made.len())
    }
    /// The type of something. In a Metal argument buffer it is the one that counts bytes.
    fn in_bytes(&self, v: &VarLayout) -> LayoutId {
        let layouts = &self.r.layouts;
        let t = &layouts.types[v.layout];
        let bytes = t.ty.filter(|_| !t.count(Class::Slot).is_zero());
        let bytes = bytes.and_then(|ty| layouts.argument_bytes(ty, t.origin));
        bytes.unwrap_or(v.layout)
    }

    fn scope(&mut self, s: &Scope) -> slag_scope {
        let fields = match &self.r.layouts.types[s.fields].shape {
            Shape::Struct(fields) => &fields[..],
            _ => &[],
        };
        let (parameters, parameter_count) = self.variables(fields);
        let own = s.buffer.and_then(|b| match &self.r.layouts.types[b].shape {
            Shape::Container { own, .. } => Some(own),
            _ => None,
        });
        slag_scope {
            parameters,
            parameter_count,
            buffer: own.map_or(ptr::null(), |own| self.variable(own)),
        }
    }

    fn entry(&mut self, e: &Entry, layout: &EntryLayout) -> *const slag_entry {
        let (parameters, parameter_count) = self.variables(&layout.params);
        let used: Vec<_> = e
            .used
            .iter()
            .flat_map(|u| u.iter())
            .map(|u| slag_used {
                space: space(u.class),
                set: u.set,
                index: u.index,
                count: amount(u.count),
            })
            .collect();
        let result = layout.result.as_ref();
        let made = slag_entry {
            size: size_of::<slag_entry>(),
            name: self.name(e.name),
            stage: stage(e.stage),
            threads: e.threads.unwrap_or_default(),
            scope: self.scope(&layout.scope),
            parameters,
            parameter_count,
            result: result.map_or(ptr::null(), |v| self.variable(v)),
            used: self.arena.list(&used),
            used_count: used.len(),
            runs_per_sample: slag_bool(layout.sample_rate as u32),
            attributes: self.attributes(&e.attrs),
            attribute_count: e.attrs.len(),
        };
        self.arena.one(made)
    }
}

fn offset(o: &Offset) -> slag_offset {
    slag_offset {
        space: space(o.class),
        set: o.set,
        index: amount(o.index),
    }
}
