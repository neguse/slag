//! Numbers for the parameters of a module.
//!
//! The order decides the numbers, and hosts rely on them, so every step follows the order of upstream.
//! 1. Places that the source chose.
//! 2. The buffer for loose data.
//! 3. Everything else, the parameters of the module before those of each entry point.
//! 4. Shifts that the host asked for.

use crate::entry;
use crate::rules::{Family, Resource, RuleSet};
use crate::size::Size;
use crate::types::{Builder, Fields, Made, count_of, offset_mut};
use crate::{Class, LayoutId, Layouts, Offset, Options, Scope, TypeLayout, Use, Var, VarLayout};
use slag_base::{Code, Diag, Diags, Id, List, Map, Name, Names, Set, Severity, Span, Text, text};
use slag_ir::*;

/// A shift that would give something a negative number.
const BELOW_ZERO: Code = Code::own(702);

/// The numbers of one class in one set that are taken.
#[derive(Default)]
pub struct Ranges(List<Range>);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Range {
    begin: Size,
    end: Size,
    owner: Option<GlobalId>,
}

impl Ranges {
    /// Takes the numbers, and returns another parameter that already had some of them.
    pub fn add(&mut self, owner: Option<GlobalId>, begin: Size, end: Size) -> Option<GlobalId> {
        let mut other = None;
        let mut from = begin;
        for i in 0..self.0.len() {
            let r = self.0[i];
            if r.end <= from || end <= r.begin {
                continue;
            }
            if r.owner.is_some() && r.owner != owner {
                other = r.owner;
            }
            if from < r.begin {
                self.0.push(Range {
                    begin: from,
                    end: r.begin,
                    owner,
                });
            }
            from = r.end;
            if from >= end {
                break;
            }
        }
        if from < end {
            self.0.push(Range {
                begin: from,
                end,
                owner,
            });
        }
        self.0.sort_by_key(|r| (r.begin, r.end));
        other
    }
    /// Takes the first gap that is large enough.
    pub fn allocate(&mut self, owner: Option<GlobalId>, count: Size) -> Size {
        let mut begin = Size::ZERO;
        for r in &self.0 {
            if r.begin >= begin + count {
                break;
            }
            begin = r.end;
        }
        self.add(owner, begin, begin + count);
        begin
    }
    fn contains(&self, index: Size) -> bool {
        self.0.iter().any(|r| r.begin <= index && index < r.end)
    }
    /// The first number at or after `from` that nobody has.
    /// It goes from range to range, because one array can take billions of numbers.
    fn free_from(&self, from: Size) -> Size {
        self.0
            .iter()
            .fold(from, |at, r| match r.begin <= at && at < r.end {
                true => r.end,
                false => at,
            })
    }
    fn overlapping(&self, begin: Size, end: Size) -> Option<&Range> {
        self.0.iter().find(|r| begin < r.end && r.begin < end)
    }
}

/// What has been decided for one class of one parameter.
#[derive(Clone, Copy)]
struct Bound {
    class: Class,
    count: Size,
    index: Size,
    set: u32,
}

/// A parameter of the module.
struct Param {
    global: GlobalId,
    layout: LayoutId,
    bound: List<Bound>,
}

/// The parameters of one entry point.
pub struct EntryParams {
    /// The struct of all parameters, before the buffer around it.
    pub fields: LayoutId,
    /// The same struct with its places counted from the start of that buffer.
    pub contents: LayoutId,
    pub scope: LayoutId,
    pub result: Option<VarLayout>,
    pub sample_rate: bool,
}

pub struct Binder<'a, P: Expanded> {
    pub types: Builder<'a, P>,
    pub names: &'a Names,
    used: Map<(u32, Class), Ranges>,
    sets: Ranges,
    /// The variables between stages that make a fragment shader run once for each sample.
    pub sampled: Set<GlobalId>,
}

/// The class order in which upstream lists what a parameter is bound to.
fn rank(class: Class) -> u8 {
    use BindClass::*;
    match class {
        Class::Bind(ConstantRegister | MetalBuffer) => 2,
        Class::Bind(ResourceRegister | MetalTexture) => 3,
        Class::Bind(UnorderedRegister) => 4,
        Class::Input => 5,
        Class::Output => 6,
        Class::Bind(SamplerRegister | MetalSampler) => 7,
        Class::Bytes => 8,
        Class::Bind(Descriptor) => 9,
        Class::Specialization => 10,
        Class::Bind(PushConstant) => 11,
        Class::SetBase => 12,
        Class::RayPayload => 14,
        Class::HitAttribute => 15,
        Class::CallablePayload => 16,
        Class::Bind(ShaderRecord) => 17,
        Class::Set => 20,
        Class::Bind(InputAttachment) => 21,
        Class::Slot => 22,
        Class::ObjectType => 26,
        Class::Object => 27,
    }
}

const DESCRIPTOR: Class = Class::Bind(BindClass::Descriptor);
const ATTACHMENT: Class = Class::Bind(BindClass::InputAttachment);

/// A register as written, such as `t3, space1`.
struct Register {
    letter: char,
    /// `None` for `register(space2)`, which places a whole block.
    class: Option<BindClass>,
    index: u32,
    set: u32,
}

pub fn assign<P: Expanded>(
    module: &Module<P>,
    options: &Options,
    names: &Names,
    diags: &mut Diags,
    out: &mut Layouts,
) {
    let mut b = Binder {
        types: Builder {
            module,
            options,
            out,
            diags,
            span: Span::NONE,
            depth: 0,
            lost: false,
        },
        names,
        used: Map::new(),
        sets: Ranges::default(),
        sampled: Set::new(),
    };
    b.run();
}

impl<'a, P: Expanded> Binder<'a, P> {
    fn run(&mut self) {
        let module = self.types.module;
        let options = self.types.options;
        for (id, g) in module.globals.iter() {
            self.types.out.globals.push(VarLayout {
                var: Var::Global(id),
                layout: self.types.out.scope.fields,
                offsets: List::new(),
                semantic: None,
                is_placed: false,
            });
            if matches!(g.kind, GlobalKind::Input | GlobalKind::Output) {
                self.types.diags.push(Diag::unsupported(
                    g.span,
                    "a value between stages that is a global variable",
                    "make it a parameter or the result of the entry point",
                ));
            }
        }
        let mut params: List<Param> = module
            .globals
            .iter()
            .filter(|(_, g)| {
                let is_param = matches!(g.kind, GlobalKind::Param | GlobalKind::Specialization(_));
                is_param && g.entry.is_none()
            })
            .map(|(global, _)| Param {
                global,
                layout: LayoutId::new(0),
                bound: List::new(),
            })
            .collect();
        for p in params.iter_mut() {
            p.layout = self.global_type(p.global);
        }
        entry::variables(self);
        let mut entries: List<EntryParams> = List::new();
        for id in module.entries.ids() {
            entries.push(entry::collect(self, id));
        }

        for p in params.iter_mut() {
            self.explicit_registers(p);
            self.explicit_descriptors(p);
        }
        for e in &entries {
            self.warn_ignored(e.contents);
            self.explicit_entry(e.contents);
        }

        let buffer = Family::of(options.platform.lang)
            .constant(Rules::Target, options)
            .resources
            .uses(Resource::ConstantBuffer, options)
            .0;
        let mut globals = None;
        if let Some((index, set)) = options.globals.filter(|_| options.has_numbers()) {
            let (at, one) = (Size::from(index), Size::ONE);
            self.sets
                .add(None, Size::from(set), Size::from(set) + Size::ONE);
            self.ranges(set, buffer.class).add(None, at, at + one);
            globals = Some((at, set));
        }
        let is_cpu = !options.has_numbers();
        let mut loose = false;
        for p in &params {
            if self.uses(p.layout, Class::Bytes).is_zero() {
                continue;
            }
            if globals.is_none() && !is_cpu {
                loose = true;
                self.warn_loose(p.global);
            }
        }
        if (loose || self.needs_default_set(&params, &entries, globals.is_some()))
            && !self.sets.contains(Size::ZERO)
        {
            self.sets.allocate(None, Size::ONE);
        }
        if loose {
            let at = self.ranges(0, buffer.class).allocate(None, buffer.size);
            globals = Some((at, 0));
        }

        for p in params.iter_mut() {
            self.complete(Some(p.global), p.layout, &mut p.bound);
        }
        let mut scopes = List::new();
        for (i, e) in entries.iter().enumerate() {
            let explicit = self.has_explicit_fields(e.contents);
            scopes.push(match explicit {
                true => {
                    let own = self.place_own_buffer(e.scope);
                    self.complete_fields(e.contents);
                    entry::Bound::OneByOne(own)
                }
                false => {
                    let mut bound = List::new();
                    self.complete(None, e.scope, &mut bound);
                    let entry = &module.entries[EntryId::new(i)];
                    let span = module.funcs[entry.func].span;
                    self.check_numbers(span, self.names.get(entry.name), &bound);
                    entry::Bound::Together(offsets_of(bound))
                }
            });
        }

        if options.has_shifts() {
            if options.globals.is_none()
                && let Some((at, set)) = &mut globals
                && let Some(by) = options.shift(BindClass::ConstantRegister, *set)
            {
                *at = at.moved(by).unwrap_or(*at);
            }
            for p in params.iter_mut() {
                self.shift(p);
            }
        }
        for p in &params {
            self.check_numbers(self.span(p.global), self.name(p.global), &p.bound);
        }

        let set = Family::of(options.platform.lang).constant(Rules::Target, options);
        let mut fields = Fields::new(set.values);
        for p in params {
            let t = &self.types.out.types[p.layout];
            let (size, align) = (t.size(), t.align);
            let mut offsets = offsets_of(p.bound);
            if !size.is_zero() {
                let at = fields.place(crate::rules::Info::bytes(size, align));
                offset_mut(&mut offsets, Class::Bytes).index = at;
                offset_mut(&mut offsets, Class::Bytes).set = 0;
            }
            let var = VarLayout {
                var: Var::Global(p.global),
                layout: p.layout,
                offsets,
                semantic: None,
                is_placed: false,
            };
            self.types.out.globals[p.global] = var.clone();
            fields.push(var);
        }
        // The other classes are not a part of this struct, because each parameter is bound by itself.
        let (t, _) = fields.finish(None, Origin::Same, set);
        let has_buffer = is_cpu || !t.size().is_zero();
        let fields = self.types.out.types.push(TypeLayout { align: 1, ..t });
        let buffer_layout = has_buffer.then(|| {
            let t = self.types.wrap(None, fields, set, Resource::ConstantBuffer);
            self.types.out.types.push(t)
        });
        let mut offsets = List::new();
        if let Some((index, set)) = globals {
            offsets.push(Offset {
                class: buffer.class,
                index,
                set,
            });
        }
        self.types.out.scope = Scope {
            fields,
            buffer: buffer_layout,
            offsets,
        };
        for (i, (e, bound)) in entries.into_iter().zip(scopes).enumerate() {
            entry::finish(self, EntryId::new(i), e, bound);
        }

        let records = self
            .used
            .iter()
            .filter(|((_, class), _)| *class == Class::Bind(BindClass::ShaderRecord))
            .flat_map(|(_, r)| r.0.iter())
            .fold(Size::ZERO, |n, r| {
                let width = r.end.finite().zip(r.begin.finite()).map(|(e, b)| e - b);
                n + Size::new(width.unwrap_or(0))
            });
        if records > Size::ONE {
            let span = module
                .globals
                .iter()
                .find(|(id, _)| {
                    self.place(*id, |at| (at == At::ShaderRecord).then_some(()))
                        .is_some()
                })
                .map_or(Span::NONE, |(_, g)| g.span);
            self.types.diags.push(
                Diag::error(
                    39020,
                    span,
                    text!("there can be one constant buffer for the shader record, but there are {records}"),
                )
                .help("put the data of all of them into one struct"),
            );
        }
        self.bindless();
    }

    /// Where bindless descriptors go, on targets that have them.
    fn bindless(&mut self) {
        let options = self.types.options;
        let p = options.platform;
        let has_heaps = match p.lang.is_d3d() {
            // Without a chosen shader model a handle in the parameters asks for one that has heaps.
            true => p.version >= (6, 6) || p.version == (0, 0) && self.types.out.has_handles,
            false => options.has_descriptors() || matches!(p.lang, Lang::Metal | Lang::Interp),
        };
        if !has_heaps {
            return;
        }
        let wanted = options.bindless_set.unwrap_or(0);
        let at = self.sets.free_from(Size::from(wanted));
        self.sets.add(None, at, at + Size::ONE);
        let Some(found) = at.small() else {
            return;
        };
        if options.bindless_set.is_some() && found != wanted {
            self.types.diags.push(
                Diag::warning(
                    39012,
                    Span::NONE,
                    text!("the descriptor set {wanted} for bindless descriptors is in use, so they are in set {found}"),
                )
                .help(text!("ask for set {found}, or move the parameters out of set {wanted}")),
            );
        }
        self.types.out.bindless_set = Some(found);
    }

    /// Takes numbers that no parameter has, but the target needs for something else.
    pub fn take(&mut self, class: Class, begin: Size, end: Size) {
        self.ranges(0, class).add(None, begin, end);
    }
    pub fn uses(&self, layout: LayoutId, class: Class) -> Size {
        count_of(&self.types.out.types[layout].uses, class)
    }
    fn ranges(&mut self, set: u32, class: Class) -> &mut Ranges {
        self.used.get_or_insert_with((set, class), Ranges::default)
    }
    /// A place that the source chose for a parameter.
    pub fn place<T>(&self, global: GlobalId, pick: impl Fn(At) -> Option<T>) -> Option<(T, Span)> {
        let module = self.types.module;
        let note = module.globals[global].note?;
        module.notes[note].place(pick)
    }
    /// The word that a message about the place of a global with this span points to.
    fn word_of_place(&self, global: GlobalId, span: Span) -> Span {
        let module = self.types.module;
        let places = module.globals[global]
            .note
            .map_or(&[][..], |n| &module.notes[n].places);
        let mut words = places
            .iter()
            .filter(|p| p.span.is_same(span))
            .map(|p| p.word);
        words.next().unwrap_or(span)
    }
    fn name(&self, global: GlobalId) -> &'a str {
        let module = self.types.module;
        let g = &module.globals[global];
        let written = g.note.and_then(|n| module.notes[n].name);
        self.names.get(written.unwrap_or(g.name))
    }
    fn span(&self, global: GlobalId) -> Span {
        self.types.module.globals[global].span
    }
    fn is_shared(&self, global: GlobalId) -> bool {
        self.place(global, |at| (at == At::Shared).then_some(()))
            .is_some()
    }
    fn origin(&self, global: GlobalId) -> Origin {
        let module = self.types.module;
        module.globals[global]
            .note
            .map_or(Origin::Same, |n| module.notes[n].origin)
    }

    fn global_type(&mut self, id: GlobalId) -> LayoutId {
        let module = self.types.module;
        let options = self.types.options;
        let g = &module.globals[id];
        let family = self.types.family();
        let is_buffer = matches!(module.types.get(g.ty), Type::ConstantBuffer { .. });
        let marked = |at| self.place(id, |a| (a == at).then_some(())).is_some();
        let set: RuleSet = if is_buffer && marked(At::ShaderRecord) {
            family.record(options)
        } else if is_buffer && marked(At::PushConstant) {
            family.push(options)
        } else if matches!(g.kind, GlobalKind::Specialization(_)) {
            family.specialization(options)
        } else {
            family.constant(Rules::Target, options)
        };
        self.types.span = g.span;
        self.types.layout(g.ty, self.origin(id), set).id
    }

    /// The rules for one parameter of an entry point.
    pub fn entry_type(&mut self, id: GlobalId) -> Made {
        let g = &self.types.module.globals[id];
        let set = self.types.family().entry_param(self.types.options);
        self.types.span = g.span;
        self.types.layout(g.ty, self.origin(id), set)
    }

    /// Reads `register(t3, space1)`. The meaning of the letter depends on the target.
    ///
    /// The checker has reported everything else that can be written there.
    fn register(&mut self, word: Name, space: Name) -> Option<Register> {
        let split = |s: &'a str| s.split_at(s.trim_end_matches(|c: char| c.is_ascii_digit()).len());
        let (letters, digits) = split(self.names.get(word));
        let is_metal = self.types.options.platform.lang == Lang::Metal;
        let class = match (letters, is_metal) {
            ("b", false) => Some(BindClass::ConstantRegister),
            ("b", true) => Some(BindClass::MetalBuffer),
            ("t", false) => Some(BindClass::ResourceRegister),
            ("t", true) => Some(BindClass::MetalTexture),
            ("s", false) => Some(BindClass::SamplerRegister),
            ("s", true) => Some(BindClass::MetalSampler),
            ("u", _) => Some(BindClass::UnorderedRegister),
            ("space", _) => None,
            _ => return None,
        };
        let index = digits.parse().ok()?;
        let set = match split(self.names.get(space)) {
            ("", "") => 0,
            ("space", digits) if class.is_some() => digits.parse().ok()?,
            _ => return None,
        };
        Some(Register {
            letter: letters.chars().next().unwrap_or(' '),
            class,
            index,
            set,
        })
    }

    /// Whether a parameter is one of the numbers that share a buffer.
    fn is_counter(&self, global: GlobalId) -> bool {
        let module = self.types.module;
        let note = module.globals[global].note;
        note.is_some_and(|n| module.notes[n].origin == Origin::Counter)
    }
    /// Records a place that the source chose, and takes its numbers.
    fn explicit(&mut self, global: GlobalId, bound: &mut List<Bound>, new: Bound) {
        if let Some(old) = bound
            .iter()
            .find(|b| b.class == new.class && !b.count.is_zero())
        {
            if (old.count, old.index, old.set) != (new.count, new.index, new.set) {
                let name = self.name(global);
                self.types.diags.push(
                    Diag::error(
                        39000,
                        self.span(global),
                        text!("the parameter '{name}' is bound to two different places"),
                    )
                    .here(text!(
                        "bound to {} and to {}",
                        place_text(old),
                        place_text(&new)
                    ))
                    .help("keep one of them"),
                );
            }
            return;
        }
        bound.retain(|b| b.class != new.class);
        bound.push(new);
        let set = Size::from(new.set);
        let other = if new.class == Class::Set {
            self.sets
                .add(Some(global), new.index, new.index + Size::ONE)
        } else {
            if new.class != ATTACHMENT {
                self.sets.add(Some(global), set, set + Size::ONE);
            }
            self.ranges(new.set, new.class)
                .add(Some(global), new.index, new.index + new.count)
        };
        // Metal has no descriptors, and what only the reflection lists there cannot meet.
        let is_listed = new.class == DESCRIPTOR && !self.types.options.has_descriptors();
        if let Some(other) = other
            && !is_listed
            && !(self.is_counter(global) && self.is_counter(other))
            && !(self.is_shared(global) && self.is_shared(other))
        {
            let (a, b) = (self.name(global), self.name(other));
            self.types.diags.push(
                Diag::warning(
                    39001,
                    self.span(global),
                    text!("the parameters '{a}' and '{b}' are bound to the same place"),
                )
                .here(text!("'{a}' is at {}", place_text(&new)))
                .note_code(39001, self.span(other), text!("'{b}' is declared here"))
                .help("give one of them another number, or none so that it gets a free one"),
            );
        }
    }

    /// `register` on targets with registers.
    fn explicit_registers(&mut self, p: &mut Param) {
        let lang = self.types.options.platform.lang;
        if !(lang.is_d3d() || lang == Lang::Metal) {
            return;
        }
        if let Some((index, _)) = self.place(p.global, |at| match at {
            At::InputAttachment(n) => Some(n),
            _ => None,
        }) {
            let new = Bound {
                class: ATTACHMENT,
                count: Size::ONE,
                index: Size::from(index),
                set: 0,
            };
            self.explicit(p.global, &mut p.bound, new);
        }
        let module = self.types.module;
        let Some(note) = module.globals[p.global].note else {
            return;
        };
        for place in &module.notes[note].places {
            let At::Register { word, space } = place.at else {
                continue;
            };
            let Some(r) = self.register(word, space) else {
                continue;
            };
            let mut class = r.class.map_or(Class::Set, Class::Bind);
            // Metal has buffers where Direct3D has `t` and `u`.
            if lang == Lang::Metal
                && matches!(r.letter, 't' | 'u')
                && self.uses(p.layout, class).is_zero()
            {
                class = Class::Bind(BindClass::MetalBuffer);
            }
            let count = self.uses(p.layout, class);
            // The letter of a writable texture chooses nothing there, like the space of a parameter block.
            if lang == Lang::Metal && count.is_zero() {
                let name = self.name(p.global);
                self.types.diags.push(
                    Diag::warning(
                        39029,
                        place.span,
                        text!("'{name}' has a register for Direct3D, which does not choose its number in Metal"),
                    )
                    .token(place.word)
                    .help("look up its number in the reflection"),
                );
            }
            let new = Bound {
                class,
                count,
                index: Size::from(r.index),
                set: r.set,
            };
            self.explicit(p.global, &mut p.bound, new);
        }
    }

    /// Descriptor sets and bindings, and registers where they stand for them.
    ///
    /// The register has chosen the number on Metal already.
    /// Upstream's reflection lists a descriptor beside it there, by the rules for Vulkan.
    fn explicit_descriptors(&mut self, p: &mut Param) {
        let options = self.types.options;
        let is_metal = options.platform.lang == Lang::Metal;
        if !options.has_descriptors() && !is_metal {
            return;
        }
        let global = p.global;
        let name = self.name(global);
        if let GlobalKind::Specialization(id) = self.types.module.globals[global].kind {
            if id == GlobalKind::UNNUMBERED {
                return;
            }
            let count = self.uses(p.layout, Class::Specialization);
            let new = Bound {
                class: Class::Specialization,
                count,
                index: Size::from(id),
                set: 0,
            };
            self.explicit(global, &mut p.bound, new);
            return;
        }
        let binding = self.place(global, |at| match at {
            At::Binding { index, set } => Some((index, set)),
            _ => None,
        });
        let mut any = false;
        if !is_metal {
            let descriptors = self.uses(p.layout, DESCRIPTOR);
            if let Some((_, span)) = self.place(global, |at| match at {
                At::Location(n) => Some(n),
                _ => None,
            }) && !descriptors.is_zero()
            {
                self.types.diags.push(
                    Diag::error(
                        39021,
                        span,
                        text!("'{name}' is not passed between stages, so it has no location"),
                    )
                    .help(
                        "use '[[vk::binding(...)]]' to choose where a buffer or resource is bound",
                    ),
                );
            }
            let sets = self.uses(p.layout, Class::Set);
            if let Some(((index, set), span)) = binding {
                if !descriptors.is_zero() {
                    any = true;
                    let new = Bound {
                        class: DESCRIPTOR,
                        count: descriptors,
                        index: Size::from(index),
                        set,
                    };
                    self.explicit(global, &mut p.bound, new);
                } else if !sets.is_zero() {
                    any = true;
                    let new = self.whole_set(global, sets, index, set, span);
                    self.explicit(global, &mut p.bound, new);
                }
            }
            let attachments = self.uses(p.layout, ATTACHMENT);
            if let Some((index, _)) = self.place(global, |at| match at {
                At::InputAttachment(n) => Some(n),
                _ => None,
            }) && !attachments.is_zero()
            {
                any = true;
                let new = Bound {
                    class: ATTACHMENT,
                    count: attachments,
                    index: Size::from(index),
                    set: 0,
                };
                self.explicit(global, &mut p.bound, new);
            }
        }
        if any {
            return;
        }
        // The register of a push constant is meant for Direct3D only, so nobody expects it to have an effect here.
        let marked = self
            .place(global, |at| {
                matches!(at, At::PushConstant | At::ShaderRecord).then_some(())
            })
            .is_some();
        let has_shifts = options.has_shifts();
        let Some(((word, space), span)) = self.place(global, |at| match at {
            At::Register { word, space } => Some((word, space)),
            _ => None,
        }) else {
            return;
        };
        let is_combined = matches!(
            self.types.module.types.get(self.types.module.globals[global].ty),
            Type::Texture(t) if t.combined
        );
        let quiet = marked || binding.is_some();
        let mut warned = marked && !has_shifts;
        if !has_shifts {
            warned |= self.warn_register(global, word, span, is_combined, quiet);
        }
        let r = self.register(word, space);
        let Some(Register {
            class: Some(class),
            index,
            set,
            ..
        }) = r
        else {
            return;
        };
        if is_combined {
            if !warned {
                self.warn_register(global, word, span, is_combined, quiet);
            }
            return;
        }
        if has_shifts && options.shift(class, set).is_none() && !warned {
            warned = self.warn_register(global, word, span, is_combined, quiet);
        }
        if warned && has_shifts {
            return;
        }
        let mut t = self.types.out.types[p.layout].clone();
        let known = t.uses.iter().find(|u| u.class == DESCRIPTOR);
        let class = match known {
            // The numbers of the register become set and binding.
            // Upstream assumes one descriptor whatever the type needs, so the next parameter gets the place of a counter.
            Some(_) if warned => DESCRIPTOR,
            None if warned => {
                t.uses.push(Use {
                    class: DESCRIPTOR,
                    count: Size::ONE,
                });
                DESCRIPTOR
            }
            _ => Class::Bind(class),
        };
        if !t.uses.iter().any(|u| u.class == class) {
            // Upstream lists the class of the register even where the type needs none of it.
            t.uses.push(Use {
                class,
                count: Size::ZERO,
            });
        }
        let count = count_of(&t.uses, class);
        if t != self.types.out.types[p.layout] {
            p.layout = self.types.out.types.push(t);
        }
        let new = Bound {
            class,
            count,
            index: Size::from(index),
            set,
        };
        self.explicit(global, &mut p.bound, new);
    }

    /// Tells that a register does not choose a descriptor. Returns whether that is so.
    fn warn_register(
        &mut self,
        global: GlobalId,
        word: Name,
        span: Span,
        is_combined: bool,
        quiet: bool,
    ) -> bool {
        if quiet {
            return false;
        }
        // Metal has none, so `explicit_registers` has told all that there is to tell.
        if !self.types.options.has_descriptors() {
            return true;
        }
        let name = self.name(global);
        let letter = self
            .names
            .get(word)
            .trim_end_matches(|c: char| c.is_ascii_digit());
        let d = if is_combined {
            Diag::warning(
                39013,
                span,
                text!(
                    "the register of '{name}' has no meaning for a texture with a sampler on Vulkan"
                ),
            )
        } else {
            Diag::warning(
                39029,
                span,
                text!(
                    "'{name}' has a register for Direct3D, but nothing that chooses its descriptor"
                ),
            )
        };
        let shift = if is_combined {
            Text::new()
        } else {
            text!(", or shift the registers with -fvk-{letter}-shift")
        };
        let d = d.token(self.word_of_place(global, span));
        self.types
            .diags
            .push(d.help(text!("add '[[vk::binding(binding, set)]]'{shift}")));
        true
    }

    fn whole_set(
        &mut self,
        global: GlobalId,
        count: Size,
        index: u32,
        set: u32,
        span: Span,
    ) -> Bound {
        if index != 0 {
            let name = self.name(global);
            let word = self.word_of_place(global, span);
            self.types.diags.push(
                Diag::error(
                    39015,
                    span,
                    text!("'{name}' takes a whole descriptor set, so it cannot start at binding {index}"),
                )
                .token(word)
                .help(text!("write '[[vk::binding(0, {set})]]'")),
            );
        }
        Bound {
            class: Class::Set,
            count,
            index: Size::from(set),
            set: 0,
        }
    }

    /// The descriptor class that `vk::binding` chooses for a parameter of an entry point.
    fn explicit_class(&self, var: &VarLayout) -> Option<(Class, u32, u32, Span)> {
        let Var::Global(global) = var.var else {
            return None;
        };
        if !self.types.options.has_descriptors() {
            return None;
        }
        let ((index, set), span) = self.place(global, |at| match at {
            At::Binding { index, set } => Some((index, set)),
            _ => None,
        })?;
        [DESCRIPTOR, Class::Set]
            .into_iter()
            .find(|c| !self.uses(var.layout, *c).is_zero())
            .map(|class| (class, index, set, span))
    }
    fn fields(&self, layout: LayoutId) -> List<VarLayout> {
        match &self.types.out.types[layout].shape {
            crate::Shape::Struct(f) => f.clone(),
            _ => List::new(),
        }
    }
    fn set_fields(&mut self, layout: LayoutId, fields: List<VarLayout>) {
        self.types.out.types[layout].shape = crate::Shape::Struct(fields);
    }
    fn has_explicit_fields(&self, layout: LayoutId) -> bool {
        self.fields(layout)
            .iter()
            .any(|f| self.explicit_class(f).is_some())
    }
    fn explicit_entry(&mut self, layout: LayoutId) {
        if !self.types.options.has_descriptors() {
            return;
        }
        let mut fields = self.fields(layout);
        for f in fields.iter_mut() {
            let Var::Global(global) = f.var else {
                continue;
            };
            let mut bound = List::new();
            let attachments = self.uses(f.layout, ATTACHMENT);
            if let Some((index, _)) = self.place(global, |at| match at {
                At::InputAttachment(n) => Some(n),
                _ => None,
            }) && !attachments.is_zero()
            {
                let new = Bound {
                    class: ATTACHMENT,
                    count: attachments,
                    index: Size::from(index),
                    set: 0,
                };
                self.explicit(global, &mut bound, new);
            }
            if let Some((class, index, set, span)) = self.explicit_class(f) {
                let count = self.uses(f.layout, class);
                let new = match class {
                    Class::Set => self.whole_set(global, count, index, set, span),
                    _ => Bound {
                        class,
                        count,
                        index: Size::from(index),
                        set,
                    },
                };
                self.explicit(global, &mut bound, new);
            }
            for b in bound {
                let o = offset_mut(&mut f.offsets, b.class);
                o.index = b.index;
                o.set = b.set;
            }
        }
        self.set_fields(layout, fields);
    }
    /// Reports places on parameters of entry points that have no effect.
    fn warn_ignored(&mut self, fields: LayoutId) {
        let module = self.types.module;
        for f in self.fields(fields) {
            let Var::Global(global) = f.var else {
                continue;
            };
            let Some(note) = module.globals[global].note else {
                continue;
            };
            let can_bind = self.types.options.has_descriptors();
            for p in &module.notes[note].places {
                let (what, help) = match p.at {
                    // An empty block needs no descriptor either, but nobody is misled about where it is.
                    At::Binding { .. }
                        if !can_bind || !module.has_resource(module.globals[global].ty) =>
                    {
                        (
                            "vk::binding",
                            "make it a parameter of the module to bind it",
                        )
                    }
                    At::Register { .. } => (
                        "register",
                        "make it a parameter of the module to choose its register",
                    ),
                    At::PushConstant => (
                        "vk::push_constant",
                        "remove it, because loose parameters of an entry point are push constants already",
                    ),
                    At::Offset(_) => ("packoffset", "put it into a 'cbuffer' to choose its offset"),
                    _ => continue,
                };
                let name = self.name(global);
                self.types.diags.push(
                    Diag::warning(
                        38010,
                        module.globals[global].span,
                        text!("'{what}' has no effect on the entry point parameter '{name}'"),
                    )
                    .note(p.span, text!("'{what}' is written here"))
                    .help(help),
                );
            }
        }
    }
    /// A descriptor for the data of an entry point whose parameters are bound one by one.
    /// Upstream gives it none, so it lands on the first parameter of the module.
    fn place_own_buffer(&mut self, scope: LayoutId) -> List<Offset> {
        let count = self.own_descriptors(scope);
        let mut offsets = List::new();
        if !count.is_zero() {
            offset_mut(&mut offsets, DESCRIPTOR).index =
                self.ranges(0, DESCRIPTOR).allocate(None, count);
        }
        offsets
    }
    /// The descriptors of the buffer around the data of an entry point, without those of its parameters.
    fn own_descriptors(&self, scope: LayoutId) -> Size {
        match &self.types.out.types[scope].shape {
            crate::Shape::Container { own, .. } => self.uses(own.layout, DESCRIPTOR),
            _ => Size::ZERO,
        }
    }
    /// Gives each parameter of an entry point its own numbers, because one of them has numbers of its own already.
    fn complete_fields(&mut self, layout: LayoutId) {
        let mut fields = self.fields(layout);
        for f in fields.iter_mut() {
            let chosen = self.explicit_class(f).map(|c| c.0);
            f.offsets
                .retain(|o| !matches!(o.class, DESCRIPTOR | Class::Set) || Some(o.class) == chosen);
            let mut bound: List<Bound> = f
                .offsets
                .iter()
                .map(|o| Bound {
                    class: o.class,
                    count: self.uses(f.layout, o.class),
                    index: o.index,
                    set: o.set,
                })
                .filter(|b| !b.count.is_zero())
                .collect();
            let owner = match f.var {
                Var::Global(g) => Some(g),
                _ => None,
            };
            self.complete(owner, f.layout, &mut bound);
            bound.sort_by_key(|b| rank(b.class));
            for b in bound {
                let o = offset_mut(&mut f.offsets, b.class);
                o.index = b.index;
                o.set = b.set;
            }
        }
        self.set_fields(layout, fields);
    }

    fn needs_default_set(
        &self,
        params: &[Param],
        entries: &[EntryParams],
        has_globals_place: bool,
    ) -> bool {
        let types = &self.types.out.types;
        let is_free = |p: &Param, class: Class| {
            !p.bound
                .iter()
                .any(|b| b.class == class && !b.count.is_zero())
        };
        let by_global = params.iter().any(|p| {
            types[p.layout].uses.iter().any(|u| {
                is_free(p, u.class)
                    && match u.class {
                        Class::Set
                        | Class::Bind(BindClass::PushConstant)
                        | Class::Specialization => false,
                        Class::Bytes => !has_globals_place,
                        _ => true,
                    }
            })
        });
        // Upstream treats variables between stages like all others here, although no set has them.
        let module = self.types.module;
        let by_variable = module.globals.iter().any(|(g, global)| {
            let layout = self.types.out.globals[g].layout;
            global.exchange.is_some() && !types[layout].uses.is_empty()
        });
        by_global
            || by_variable
            || entries.iter().any(|e| {
                types[e.scope].uses.iter().any(|u| match u.class {
                    Class::Bind(BindClass::PushConstant | BindClass::InputAttachment)
                    | Class::Set
                    | Class::Input
                    | Class::Output
                    | Class::HitAttribute
                    | Class::RayPayload => false,
                    class => {
                        let mut users = 0;
                        let all_chosen = self.fields(e.contents).iter().all(|f| {
                            if self.uses(f.layout, class).is_zero() {
                                return true;
                            }
                            users += 1;
                            self.explicit_class(f).is_some_and(|c| c.0 == class)
                        });
                        let has_buffer = !self.own_descriptors(e.scope).is_zero();
                        class != DESCRIPTOR || has_buffer || !all_chosen || users == 0
                    }
                })
            })
    }

    /// Finds numbers for all classes that have none yet.
    fn complete(&mut self, owner: Option<GlobalId>, layout: LayoutId, bound: &mut List<Bound>) {
        let uses = self.types.out.types[layout].uses.clone();
        let is_free =
            |bound: &[Bound], class| !bound.iter().any(|b| b.class == class && !b.count.is_zero());
        let mut sets = Size::ZERO;
        for u in uses.iter().filter(|u| is_free(bound, u.class)) {
            sets += match u.class {
                Class::Bytes => Size::ZERO,
                Class::Set => u.count,
                _ if u.count == Size::UNBOUNDED => Size::ONE,
                _ => Size::ZERO,
            };
        }
        let mut next = match sets.is_zero() {
            true => Size::ZERO,
            false => self.sets.allocate(None, sets),
        };
        for u in &uses {
            if !is_free(bound, u.class) {
                continue;
            }
            bound.retain(|b| b.class != u.class);
            let (index, set) = if u.class == Class::Set {
                let at = next;
                next += u.count;
                (at, 0)
            } else if u.count == Size::UNBOUNDED {
                let at = next;
                next += Size::ONE;
                (Size::ZERO, at.small().unwrap_or(u32::MAX))
            } else {
                (self.ranges(0, u.class).allocate(owner, u.count), 0)
            };
            bound.push(Bound {
                class: u.class,
                count: u.count,
                index,
                set,
            });
        }
    }

    /// Reports numbers that no target can write, which would otherwise be cut off somewhere on the way.
    fn check_numbers(&mut self, span: Span, name: &str, bound: &[Bound]) {
        let is_lost = |b: &Bound| {
            let last = b.index + Size::new(b.count.finite().unwrap_or(1).saturating_sub(1));
            b.class != Class::Bytes && !b.count.is_zero() && last.small().is_none()
        };
        if bound.iter().any(is_lost) {
            self.types.diags.push(
                Diag::new(
                    Severity::Error,
                    Code::UNSUPPORTED,
                    span,
                    text!("the numbers up to 4294967295 are not enough to bind '{name}'"),
                )
                .help("give the arrays before it a length, or move them to another descriptor set or register space"),
            );
        }
    }
    /// Moves registers to the numbers that the host wants, and looks for descriptors that are already there.
    fn shift(&mut self, p: &mut Param) {
        for b in p.bound.iter_mut() {
            let Class::Bind(class) = b.class else {
                continue;
            };
            let Some(by) = self.types.options.shift(class, b.set) else {
                continue;
            };
            match b.index.moved(by) {
                Some(index) => b.index = index,
                None if b.count.is_zero() => {}
                None => {
                    let (name, from) = (self.name(p.global), b.index);
                    let what = text!(
                        "'{name}' has the register {from}, which a shift by {by} moves below 0"
                    );
                    let d = Diag::new(Severity::Error, BELOW_ZERO, self.span(p.global), what);
                    self.types.diags.push(d.help(
                        "give it a larger register, or choose a shift that is not smaller than the first register",
                    ));
                }
            }
        }
        for b in &p.bound {
            let is_register = matches!(
                b.class,
                Class::Bind(
                    BindClass::ConstantRegister
                        | BindClass::ResourceRegister
                        | BindClass::UnorderedRegister
                        | BindClass::SamplerRegister
                )
            );
            if !is_register || b.count.is_zero() {
                continue;
            }
            let Some(clash) = self
                .used
                .get(&(b.set, DESCRIPTOR))
                .and_then(|r| r.overlapping(b.index, b.index + b.count))
                .copied()
            else {
                continue;
            };
            let name = self.name(p.global);
            let other = clash.owner.map_or("another parameter", |g| self.name(g));
            let mut d = Diag::error(
                39025,
                self.span(p.global),
                text!(
                    "the shifted register of '{name}' meets the descriptor of '{other}' at binding {} of set {}",
                    b.index.max(clash.begin),
                    b.set
                ),
            )
            .help("choose a larger shift, or shift the other class of registers too");
            if let Some(g) = clash.owner {
                d = d.label(self.span(g), text!("'{other}' is here"));
            }
            self.types.diags.push(d);
        }
    }

    /// Warnings about data outside of any buffer.
    fn warn_loose(&mut self, global: GlobalId) {
        let module = self.types.module;
        let name = self.name(global);
        let span = self.span(global);
        let binding = self.place(global, |at| matches!(at, At::Binding { .. }).then_some(()));
        let location = self.place(global, |at| matches!(at, At::Location(_)).then_some(()));
        if let Some((_, at)) = binding.or(location) {
            self.types.diags.push(
                Diag::warning(
                    31104,
                    at,
                    text!("'{name}' is loose data, which has no place of its own"),
                )
                .label(span, "this is outside of any buffer")
                .help("put it into a 'ConstantBuffer', which can be bound"),
            );
        }
        let g = &module.globals[global];
        if matches!(g.kind, GlobalKind::Specialization(_)) {
            self.types.diags.push(
                Diag::warning(
                    39019,
                    span,
                    text!("the target has no specialization constants, so the host sets '{name}' in a buffer"),
                )
                .help("add 'static' to always use the value that is written here"),
            );
        } else if g.note.is_some_and(|n| module.notes[n].implicit) {
            self.types.diags.push(
                Diag::warning(
                    39019,
                    span,
                    text!("'{name}' is a parameter that the host has to set, not a variable"),
                )
                .help("add 'static' to make it a variable, or 'uniform' to keep it a parameter"),
            );
        }
        if let Some((_, at)) = binding {
            self.types.diags.push(
                Diag::warning(
                    39071,
                    at,
                    text!("the binding of '{name}' has no effect, because loose data shares one constant buffer"),
                )
                .label(span, "this is outside of any buffer")
                .help("declare it inside a 'cbuffer' or 'ConstantBuffer' to bind it"),
            );
        }
    }
}

fn offsets_of(mut bound: List<Bound>) -> List<Offset> {
    bound.sort_by_key(|b| rank(b.class));
    bound
        .iter()
        // A register can name a class that the type does not use.
        .filter(|b| !b.count.is_zero())
        .map(|b| Offset {
            class: b.class,
            index: b.index,
            set: b.set,
        })
        .collect()
}

fn place_text(b: &Bound) -> Text {
    match b.class {
        Class::Set => text!("set {}", b.index),
        ATTACHMENT => text!("input attachment {}", b.index),
        Class::Specialization => text!("specialization constant {}", b.index),
        DESCRIPTOR => text!("binding {} of set {}", b.index, b.set),
        Class::Bind(c) => {
            let name = c.name();
            let gap = if name.len() == 1 { "" } else { " " };
            text!("{name}{gap}{} in space {}", b.index, b.set)
        }
        _ => text!("{}", b.index),
    }
}
