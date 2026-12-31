//! Declares the arrays of descriptors from which shaders take resources by a number.
//!
//! [`Op::Descriptor`] and [`Op::DescriptorHeap`] name resources by numbers that the host gives. No target has such instructions.
//! Direct3D and Vulkan have arrays of descriptors instead, and every type of resource needs an array of its own at the same place.
//! After this pass each such resource is an element of a global, like a resource in an array that the program declares.

use crate::facts::{Facts, Tables, split};
use crate::reduce;
use crate::resources::separated;
use slag_base::{Diag, Diags, List, Loc, Map, Names, Span, text};
use slag_ir::*;

/// Replaces these instructions in the functions of `order`. `set` is the descriptor set that layout has left for the arrays.
///
/// Gives `None` when the target has no arrays of descriptors.
pub fn declare_heaps(
    m: &mut Module<Mono>,
    order: &[FuncId],
    platform: &Platform,
    set: Option<u32>,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<()> {
    let before = diags.errors();
    let has_any = |f: &Func<Mono>| {
        let b = &f.body;
        let named = |i: &Inst| match i.op {
            Op::Descriptor | Op::DescriptorHeap => true,
            Op::NonUniform => !matches!(m.types.get(b.values[i.results.at(0)]), Type::Scalar(_)),
            _ => false,
        };
        b.insts.iter().any(|(_, i)| named(i))
    };
    let found: List<FuncId> = order
        .iter()
        .copied()
        .filter(|&f| has_any(&m.funcs[f]))
        .collect();
    let (mut t, funcs) = split(m);
    let first = t.globals.len() as u32;
    let mut edit = Declare {
        t: &mut t,
        platform,
        set,
        names,
        diags,
        heaps: Map::new(),
        first,
        new: List::new(),
    };
    for f in found {
        funcs[f].body = Copier::run(&funcs[f].body, &mut edit);
    }
    for g in edit.new {
        m.globals.push(g);
    }
    (diags.errors() == before).then_some(())
}

struct Declare<'a, 'b> {
    t: &'a mut Tables<'b>,
    platform: &'a Platform,
    set: Option<u32>,
    names: &'a mut Names,
    diags: &'a mut Diags,
    /// The arrays by the type of their elements and by their binding. The heaps that the device itself has are without one.
    heaps: Map<(TypeId, Option<u32>), GlobalId>,
    /// The number that the first new global will have. They join the others when nothing looks at those any more.
    first: u32,
    new: List<Global>,
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

impl Declare<'_, '_> {
    fn component(&mut self, c: C, v: Val, k: u32) -> Val {
        let k = Facts::<Mono>::uint(self.t, k);
        let uint = Facts::<Mono>::uint_ty(self.t);
        reduce::val(self.t, &mut c.out, Op::Elem, 0, &[v, k], uint)
    }
    /// Reports something that this target cannot express, and gives a value in its place.
    fn unsupported(&mut self, loc: Loc, what: &str, ty: TypeId, help: &str) -> Val {
        let lang = self.platform.lang.title();
        self.diags.push(Diag::unsupported(
            Span::at(loc, 1),
            text!("{what} in {lang}"),
            help,
        ));
        Facts::<Mono>::undef(self.t, ty)
    }
    /// The element of an array of descriptors.
    fn element(&mut self, c: C, ty: TypeId, index: Val) -> Val {
        // Every thread may take another element, and SPIR-V wants to know it only of arrays with a binding.
        let index = match c.out.def(index) {
            Some(i)
                if self.platform.lang == Lang::Spirv
                    && c.out.body().insts[i].op == Op::NonUniform =>
            {
                c.out.body().args(i)[0]
            }
            _ => index,
        };
        let heap = self.heap(ty, None);
        let heap = Val::constant(self.t.consts.add(Const::Global(heap)));
        let ptr = self.t.types.ptr(ty, Space::Handle);
        let at = c.out.val(Op::ElemPtr, 0, &[heap, index], ptr);
        c.out.val(Op::Load, 0, &[at], ty)
    }
    fn heap(&mut self, elem: TypeId, binding: Option<u32>) -> GlobalId {
        // Direct3D has one array for samplers and one for everything else, so the binding says nothing.
        let binding = binding.filter(|_| !self.platform.lang.is_d3d());
        if let Some(&g) = self.heaps.get(&(elem, binding)) {
            return g;
        }
        let set = self.set.unwrap_or(0);
        let place = binding.map(|index| Binding {
            class: BindClass::Descriptor,
            set,
            index,
            is_open: false,
        });
        let ty = self.t.types.add(Type::RuntimeArray { elem, stride: 0 });
        let g = GlobalId(self.first + self.new.len() as u32);
        self.new.push(Global {
            format: Format::UNKNOWN,
            coherent: false,
            memory_words: MemoryWords::default(),
            exchange: None,
            is_kept: false,
            called: None,
            semantic: None,
            made: true,
            name: self.names.add("__slang_resource_heap"),
            ty,
            kind: GlobalKind::Heap,
            space: Space::Handle,
            init: None,
            bindings: place.into_iter().collect(),
            io: None,
            entry: None,
            note: None,
            span: Span::NONE,
        });
        self.heaps.insert((elem, binding), g);
        g
    }
    /// All descriptors of a type.
    fn all(&mut self, c: C, id: InstId) -> Val {
        let i = c.src.insts[id];
        let ty = c.src.values[i.results.at(0)];
        let Type::RuntimeArray { elem, .. } = self.t.types.get(ty) else {
            unreachable!("a heap is an array");
        };
        let lang = self.platform.lang;
        if lang == Lang::Metal {
            return self.unsupported(
                i.loc,
                "resources that a number names",
                ty,
                "bind an array of these resources, and choose from that",
            );
        }
        if matches!(self.t.types.get(elem), Type::Struct(_)) {
            let what = "texture with its own sampler that a number names";
            let d = Diag::absent(Span::at(i.loc, 1), lang.device(), what);
            self.diags
                .push(d.help("use a 'Texture2D.Handle' and a 'SamplerState.Handle'"));
            return Facts::<Mono>::undef(self.t, ty);
        }
        let is_attachment =
            matches!(self.t.types.get(elem), Type::Texture(t) if t.shape == TexShape::Subpass);
        if is_attachment && lang == Lang::Glsl {
            // The language wants the number of the attachment at the declaration.
            return self.unsupported(
                i.loc,
                "a subpass input that a number names",
                ty,
                "bind the subpass input as a variable",
            );
        }
        let binding = c.val(c.src.args(id)[0], self);
        let Some(binding) = Facts::<Mono>::number(self.t, binding) else {
            self.diags.push(
                Diag::error(
                    40012,
                    Span::at(i.loc, 1),
                    "expected a compile-time constant",
                )
                .help("write the number of the binding here"),
            );
            return Facts::<Mono>::undef(self.t, ty);
        };
        let binding = Some(binding as u32);
        let is_taken = |&(e, b): &(TypeId, Option<u32>)| b == binding && e != elem;
        if lang == Lang::Wgsl && self.heaps.keys().any(is_taken) {
            // Other languages can declare several arrays at one binding and take from each what it holds.
            let what = "way to declare arrays of several types at one binding";
            self.diags.push(
                Diag::absent(Span::at(i.loc, 1), lang.device(), what)
                    .help("write 'export T getDescriptorFromHandle<T : IOpaqueDescriptor>(DescriptorHandle<T> h)', and give each type its own binding there with '__getDynamicResourceHeap<T>(binding)'"),
            );
            return Facts::<Mono>::undef(self.t, ty);
        }
        let heap = self.heap(elem, binding);
        let heap = Val::constant(self.t.consts.add(Const::Global(heap)));
        c.out.val(Op::Load, 0, &[heap], ty)
    }
    fn descriptor(&mut self, c: C, id: InstId) -> Val {
        let i = c.src.insts[id];
        let ty = c.src.values[i.results.at(0)];
        if !self.platform.lang.has_heaps() {
            return self.unsupported(
                i.loc,
                "resources that a pair of numbers names",
                ty,
                "bind an array of these resources, and choose from that",
            );
        }
        let name = c.val(c.src.args(id)[0], self);
        let first = self.component(c, name, 0);
        // A texture with its own sampler. The two are in different arrays, and each has a number of its own.
        let (join, fields) = match self.t.types.get(ty) {
            Type::Struct(s) => {
                let fields = self.t.structs[s].fields.iter().map(|f| f.ty).collect();
                (Op::Make, fields)
            }
            Type::Texture(t) if t.combined => {
                (Op::TexCombine, List::from(separated(self.t.types, t)))
            }
            _ => return self.element(c, ty, first),
        };
        let second = self.component(c, name, 1);
        let parts: List<Val> = fields
            .into_iter()
            .map(|ty| match self.t.types.get(ty) {
                Type::Sampler { .. } => self.element(c, ty, second),
                _ => self.element(c, ty, first),
            })
            .collect();
        c.out.val(join, 0, &parts, ty)
    }
    /// The promise that a name is not uniform, given for each of its numbers, because only a number can be an index.
    fn each_nonuniform(&mut self, c: C, id: InstId, n: u8) -> Val {
        let ty = c.src.values[c.src.insts[id].results.at(0)];
        let v = c.val(c.src.args(id)[0], self);
        let uint = Facts::<Mono>::uint_ty(self.t);
        let mut parts = List::new();
        for k in 0..u32::from(n) {
            let part = self.component(c, v, k);
            parts.push(c.out.val(Op::NonUniform, 0, &[part], uint));
        }
        c.out.val(Op::Make, 0, &parts, ty)
    }
}

impl Edit<Mono, Mono> for Declare<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let new = match i.op {
            Op::Descriptor => self.descriptor(c, id),
            Op::DescriptorHeap => self.all(c, id),
            Op::NonUniform => {
                let ty = c.src.values[i.results.at(0)];
                match self.t.types.get(ty) {
                    Type::Scalar(_) => return false,
                    Type::Vector(_, n) => self.each_nonuniform(c, id, n),
                    // The handle is the resource itself on this target, and no number names it.
                    _ => c.val(c.src.args(id)[0], self),
                }
            }
            _ => return false,
        };
        c.map(i.results.at(0), new);
        true
    }
}
