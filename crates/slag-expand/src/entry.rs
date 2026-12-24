//! Entry points, and the variables outside of functions.

use crate::func::Replace;
use crate::{Entry, Expansion, Instance};
use slag_base::{Code, Diag, List, Name, Severity, Span, text};
use slag_ir::*;
use slag_sema::{Kind, ModuleId, Res, ThreadCount, World, flag, wrong_thread_count};
use slag_syntax::{Ast, DeclId, Expr, ModKind, Word};

const WRITTEN: Code = Code::own(801);

/// An entry point whose parameters have been looked at.
#[derive(Clone, Default, Debug)]
pub(crate) struct Open {
    /// The variable for each parameter that the host provides.
    uniforms: List<Option<GlobalId>>,
    /// What is known about each of the other parameters.
    varyings: List<(Option<Io>, Option<NoteId>)>,
    params: List<EntryParam>,
    threads: [Count; 3],
    setup: Setup,
    result: Option<NoteId>,
}

pub(crate) fn format_of_member(w: &World, s: Sym) -> Format {
    format_of(w, &w.ast_of(s), w.syms[s].decl)
}
/// What the words before a member say about its memory, and whether all threads see what is written there.
pub(crate) fn memory_of_member(w: &World, s: Sym) -> (bool, MemoryWords) {
    memory_of(&w.ast_of(s), w.syms[s].decl)
}
/// What a `buffer` block of GLSL allows, where each block is a type of its own.
pub(crate) fn access_of_block(w: &World, content: TermId) -> Access {
    let Term::Ref { sym, .. } = w.terms.get(content) else {
        return Access::ReadWrite;
    };
    let (ast, d) = (w.ast_of(sym), w.syms[sym].decl);
    match (ast.has(d, Word::ReadOnly), ast.has(d, Word::WriteOnly)) {
        (true, false) => Access::Read,
        (false, true) => Access::Write,
        _ => Access::ReadWrite,
    }
}
fn memory_of(ast: &Ast, d: DeclId) -> (bool, MemoryWords) {
    let has = |w| ast.has(d, w);
    let words = MemoryWords::from_flags([
        has(Word::Volatile),
        has(Word::Restrict),
        has(Word::ReadOnly),
        has(Word::WriteOnly),
    ]);
    // What may change at any time is changed by other threads.
    let coherent = has(Word::Coherent) || has(Word::GloballyCoherent) || words.is_volatile;
    (coherent, words)
}

/// The format that a declaration of an image names. The checker has reported a name that is no format.
fn format_of(w: &World, ast: &Ast, d: DeclId) -> Format {
    let mut names = ast.mods(d).iter().filter_map(|m| match m.kind {
        ModKind::Attribute if w.name(m.name) == "vk::image_format" => {
            match ast.exprs[*ast.args(m.args).first()?] {
                Expr::Str(n) => Some(n),
                _ => None,
            }
        }
        ModKind::Layout => Some(m.name),
        _ => None,
    });
    names
        .find_map(|n| Format::from_name(w.name(n)))
        .unwrap_or(Format::UNKNOWN)
}

/// What the words after the colon and before the type say about a value that is exchanged between stages.
fn io_of_decl(w: &World, ast: &Ast, d: DeclId) -> Option<Io> {
    let mut io = Io::default();
    let mut found = false;
    for m in ast.mods(d) {
        match m.kind {
            ModKind::Semantic => {
                io.semantic = m.name;
                io.index = m.data;
                io.system = System::from_semantic(w.name(m.name));
                found = true;
            }
            ModKind::Word(word) => {
                let i = &mut io.interp;
                if word == Word::Payload {
                    io.system = Some(System::MeshPayload);
                    found = true;
                }
                let flag = match word {
                    Word::NoInterpolation | Word::Flat => &mut i.flat,
                    Word::NoPerspective => &mut i.no_perspective,
                    Word::Centroid => &mut i.centroid,
                    Word::Sample => &mut i.sample,
                    Word::PerVertex => &mut i.per_vertex,
                    _ => continue,
                };
                *flag = true;
                found = true;
            }
            ModKind::Attribute if w.name(m.name) == "vk::invariant" => {
                io.invariant = true;
                found = true;
            }
            _ => {}
        }
    }
    found.then_some(io)
}

pub(crate) fn io_of(w: &World, s: Sym) -> Option<Io> {
    io_of_decl(w, &w.ast_of(s), w.syms[s].decl)
}

/// The places that the source chooses for a parameter or member. `s` is the declaration around it, or itself.
fn places_of(w: &mut World, s: Sym, ast: &Ast, d: DeclId) -> Res<List<Place>> {
    let mut out = List::new();
    // `layout(binding = 1, set = 2)` says one thing in two entries.
    let mut binding: Option<(u32, u32, Span)> = None;
    for m in ast.mods(d) {
        let at = match m.kind {
            ModKind::Register => {
                let word = text!("{}{}", w.name(m.name), m.data);
                let space = match ast.args(m.args).first().map(|&e| ast.exprs[e]) {
                    Some(Expr::Name(n)) => n,
                    _ => Name::NONE,
                };
                At::Register {
                    word: w.names.add(&word),
                    space,
                }
            }
            ModKind::PackOffset => At::Offset(m.data * 4),
            ModKind::Layout => {
                let n = w.numbers(s, ast, m)?.first().copied().unwrap_or(0);
                match w.name(m.name) {
                    "binding" => {
                        let b = binding.get_or_insert((n, 0, m.span));
                        b.0 = n;
                        continue;
                    }
                    "set" => {
                        let b = binding.get_or_insert((0, n, m.span));
                        b.1 = n;
                        continue;
                    }
                    "location" => At::Location(n),
                    "index" => At::Index(n),
                    "input_attachment_index" => At::InputAttachment(n),
                    "push_constant" => At::PushConstant,
                    "shaderRecordEXT" | "shaderRecordNV" => At::ShaderRecord,
                    _ => continue,
                }
            }
            ModKind::Attribute => {
                let n = w.numbers(s, ast, m)?;
                let first = n.first().copied().unwrap_or(0);
                match w.name(m.name) {
                    "vk::binding" => At::Binding {
                        index: first,
                        set: n.get(1).copied().unwrap_or(0),
                    },
                    "vk::location" => At::Location(first),
                    "vk::index" => At::Index(first),
                    "vk::offset" => At::Byte(first),
                    "vk::input_attachment_index" => At::InputAttachment(first),
                    "vk::push_constant" => At::PushConstant,
                    "vk::shader_record" => At::ShaderRecord,
                    _ => continue,
                }
            }
            _ => continue,
        };
        out.push(Place { at, span: m.span });
    }
    if let Some((index, set, span)) = binding {
        out.push(Place {
            at: At::Binding { index, set },
            span,
        });
    }
    Ok(out)
}

impl Expansion {
    /// What a type was before expansion, looking through arrays and buffers.
    fn origin_of(&mut self, w: &mut World, t: TermId) -> Origin {
        let mut t = t;
        loop {
            if let Some((elem, _)) = w.as_array(t) {
                t = elem;
                continue;
            }
            if let Some((_, n)) = w.as_vector(t) {
                return if w.terms.as_int(n) == Some(1) {
                    Origin::Vector1
                } else {
                    Origin::Same
                };
            }
            if w.is_enum(t).is_some() {
                let name = w.show(t);
                return Origin::Enum(w.names.add(&name));
            }
            let Term::Ref { sym, args } = w.terms.get(t) else {
                return Origin::Same;
            };
            let magic = w.magic.get(&sym).map_or("", |&m| w.name(m));
            match magic.split(' ').next().unwrap_or("") {
                "tbuffer" => return Origin::TextureBuffer,
                "storage" => return Origin::StorageBlock,
                "counter" => return Origin::Counter,
                "patch" if magic == "patch input" => return Origin::InputPatch,
                "patch" => return Origin::OutputPatch,
                "outlet" => {
                    return match magic {
                        "outlet indices" => Origin::Indices,
                        "outlet vertices" | "outlet primitives" => Origin::Vertices,
                        _ => Origin::Stream,
                    };
                }
                "ptr" | "cbuffer" | "block" | "structured" => match w.terms.list(args).first() {
                    Some(&inner) => t = inner,
                    None => return Origin::Same,
                },
                _ => return Origin::Same,
            }
        }
    }
    /// Whose points a parameter with this note holds.
    fn patch_of(&self, note: Option<NoteId>) -> Option<Patch> {
        match self.module.notes[note?].origin {
            Origin::InputPatch => Some(Patch::Received),
            Origin::OutputPatch => Some(Patch::Made),
            _ => None,
        }
    }
    /// Collects what the source says about a declaration and the code does not need.
    pub(crate) fn note_of(&mut self, w: &mut World, s: Sym, ty: TermId) -> Res<Option<NoteId>> {
        let ast = w.ast_of(s);
        let d = w.syms[s].decl;
        self.note_of_decl(w, s, &ast, d, ty)
    }
    fn note_of_decl(
        &mut self,
        w: &mut World,
        s: Sym,
        ast: &Ast,
        d: DeclId,
        ty: TermId,
    ) -> Res<Option<NoteId>> {
        let ty = w.norm(ty).unwrap_or(ty);
        let note = Note {
            origin: self.origin_of(w, ty),
            places: places_of(w, s, ast, d)?,
            attrs: w.own_attributes(s, ast, d)?,
            shared: ast.has(d, Word::Shared),
            span: ast.decls[d].name_span,
            ..Note::default()
        };
        let is_empty = note.origin == Origin::Same
            && note.places.is_empty()
            && note.attrs.is_empty()
            && !note.shared;
        Ok((!is_empty).then(|| self.note(note)))
    }

    // Variables outside of functions.

    /// The modules of the program in the order in which their parameters are numbered: the main one, then level by level what they import.
    pub(crate) fn modules(&self, w: &World) -> List<ModuleId> {
        let mut out = self.program.modules.clone();
        let mut i = 0;
        while i < out.len() {
            for &m in &w.modules[out[i]].imports {
                if !out.contains(&m) {
                    out.push(m);
                }
            }
            i += 1;
        }
        out
    }
    /// Enters all parameters of the program, also those that no entry point uses, because they take numbers too.
    pub(crate) fn parameters(&mut self, w: &mut World) -> Res<()> {
        for m in self.modules(w) {
            let mut scopes = List::from([w.modules[m].root]);
            let mut i = 0;
            while i < scopes.len() {
                for s in List::from(w.children_of(scopes[i])) {
                    w.own_global(s)?;
                    match w.kind(s) {
                        // What a namespace contains comes after everything beside it.
                        Kind::Namespace => scopes.push(s),
                        // A program can name these variables by their number alone.
                        Kind::Global | Kind::Block
                            if is_parameter(w, s) || w.ray_space(s).is_some() =>
                        {
                            let t = w.terms.add(Term::Ref {
                                sym: s,
                                args: ListId::EMPTY,
                            });
                            // An `extern` parameter is the one that another module exports.
                            let t = w.norm(t)?;
                            if !t.is_error() {
                                self.global(w, t)?;
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
        }
        Ok(())
    }
    /// The variable for a term that names one.
    pub(crate) fn global(&mut self, w: &mut World, t: TermId) -> Res<GlobalId> {
        let key = w.without_proofs(t);
        if let Some(&g) = self.globals.get(&key) {
            return Ok(g);
        }
        let Term::Ref { sym, args } = w.terms.get(t) else {
            unreachable!("only a declaration can be a variable")
        };
        let data = w.syms[sym];
        let at = core::mem::replace(&mut self.at, data.span);
        let (ty, inner) = if data.kind == Kind::Block {
            let ty = w.block_type(sym)?;
            (ty, ty)
        } else {
            let ty = w.type_of(sym)?;
            let ty = w.fill(ty, args)?;
            self.check_global(w, ty, data.span);
            let buffer = match w.counter_buffer(sym)? {
                Some(buffer) => Some(buffer),
                None => w.pushed_buffer(sym)?,
            };
            (buffer.unwrap_or(ty), ty)
        };
        let ast = w.ast_of(sym);
        let (coherent, memory_words) = memory_of(&ast, data.decl);
        self.check_coherent(w, coherent, ty)?;
        let id = self.ty(w, ty)?;
        let mut note = self.note_of(w, sym, inner)?;
        let mut exchange = None;
        let (kind, space) = if w.has(sym, flag::SHARED) {
            (GlobalKind::Shared, Space::Shared)
        } else if w.is_specialized(sym) {
            let number = w.constant_number(sym)?.unwrap_or(GlobalKind::UNNUMBERED);
            (GlobalKind::Specialization(number), Space::Private)
        } else if let Some(mode) = exchange_of(w, sym, &ast, data.decl) {
            // The hardware has its own places for the built-in variables.
            exchange = (!w.has(sym, flag::LIBRARY)).then_some(mode);
            self.exchanged.push(Exchanged {
                global: GlobalId(self.module.globals.len() as u32),
                mode,
                primitive: crate::setup::received(&ast, data.decl),
            });
            (GlobalKind::Static, Space::Private)
        } else if is_parameter(w, sym) {
            if data.kind == Kind::Global
                && !ast.has(data.decl, Word::Uniform)
                && self.may_have_data(id)
            {
                note = Some(self.mark_implicit(note, data.span));
            }
            (GlobalKind::Param, self.param_space(id))
        } else if let Some(space) = w.ray_space(sym) {
            (GlobalKind::Static, space)
        } else {
            (GlobalKind::Static, Space::Private)
        };
        let is_special = matches!(kind, GlobalKind::Specialization(_));
        let mut io = io_of_decl(w, &ast, data.decl);
        if kind == GlobalKind::Static && space != Space::Private {
            io.get_or_insert_default().location = Some(location_of(w, sym, &ast, data.decl)?);
        }
        let global = Global {
            format: format_of(w, &ast, data.decl),
            coherent,
            memory_words,
            exchange,
            name: data.name,
            ty: id,
            kind,
            space,
            // A specialization constant without a default value is zero on every target.
            init: is_special.then(|| self.module.consts.add(Const::Zero(id))),
            bindings: List::new(),
            io,
            entry: None,
            note,
            span: data.span,
        };
        let g = self.module.globals.push(global);
        self.globals.insert(key, g);
        // What a block has in that place is the name of its variable.
        let has_start = data.kind != Kind::Block && (is_special || kind == GlobalKind::Static);
        if has_start && ast.decls[data.decl].init.is_some() {
            self.starts.push(crate::Start {
                global: g,
                sym,
                args,
                func: None,
            });
        }
        self.at = at;
        Ok(g)
    }
    /// Whether a parameter of this type can contain more than what the host binds. Layout knows for sure.
    fn may_have_data(&self, ty: TypeId) -> bool {
        let mut t = self.module.types.get(ty);
        while let Type::Array { elem, .. } | Type::RuntimeArray { elem, .. } = t {
            t = self.module.types.get(elem);
        }
        !t.is_resource()
    }
    /// Notes that nothing in the source says that the host sets this, so that layout can ask whether it is meant.
    fn mark_implicit(&mut self, note: Option<NoteId>, span: Span) -> NoteId {
        let note = note.unwrap_or_else(|| {
            self.note(Note {
                span,
                ..Note::default()
            })
        });
        self.module.notes[note].implicit = true;
        note
    }
    fn param_space(&self, ty: TypeId) -> Space {
        // The place of a resource is where the host binds it. Plain numbers go into a buffer that layout makes.
        if self.module.structs.is_empty() || !self.may_have_resource(ty) {
            match self.module.types.get(ty) {
                t if t.is_resource() => Space::Handle,
                _ => Space::Uniform,
            }
        } else {
            Space::Handle
        }
    }
    fn may_have_resource(&self, ty: TypeId) -> bool {
        self.module.has_resource(ty)
    }
    /// Decides how each `static` variable gets its initial value.
    ///
    /// The values that are not constant are computed when an entry point starts.
    pub(crate) fn next_start(&mut self, w: &mut World) -> Res<bool> {
        let Some(at) = self.starts.iter().position(|s| s.func.is_none()) else {
            return Ok(false);
        };
        let s = self.starts[at];
        let f = self.init_function(w, s.sym, s.args)?;
        if let GlobalKind::Specialization(_) = self.module.globals[s.global].kind {
            let value = self.default_value(w, s.global, f)?;
            self.module.globals[s.global].init = Some(value);
            self.starts.remove(at);
        } else if let Some(c) = self.constant_result(w, f)?
            // Memory that other shaders see does not start with a value.
            && self.module.globals[s.global].space == Space::Private
        {
            let g = &mut self.module.globals[s.global];
            g.init = Some(c);
            if w.is_constant(s.sym) {
                g.kind = GlobalKind::Const;
            }
            self.starts.remove(at);
        } else {
            self.starts[at].func = Some(f);
        }
        Ok(true)
    }

    // Entry points.

    /// Whether a parameter of this type is always bound by the host.
    fn is_bound(&self, ty: TypeId) -> bool {
        match self.module.types.get(ty) {
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => self.is_bound(elem),
            Type::Ptr { .. } => true,
            t => t.is_resource(),
        }
    }
    /// Whether every part of a struct says what it exchanges.
    fn has_semantics(&self, ty: TypeId) -> bool {
        match self.module.types.get(ty) {
            Type::Struct(s) => {
                let fields = &self.module.structs[s].fields;
                !fields.is_empty()
                    && fields.iter().all(|f| {
                        f.io.is_some_and(|io| !io.semantic.is_none()) || self.has_semantics(f.ty)
                    })
            }
            _ => false,
        }
    }
    /// Turns the `uniform` parameters of an entry point into variables.
    pub(crate) fn open_entry(&mut self, w: &mut World, e: Entry) -> Res<Open> {
        let id = EntryId(self.module.entries.len() as u32);
        let Term::Ref { sym, args } = w.terms.get(e.func) else {
            return Ok(Open::default());
        };
        let sig = w.sig(sym)?;
        let sig = w.fill_sig(sig, args)?;
        let ast = w.ast_of(sym);
        let decl = w.syms[sym].decl;
        let threads = self.threads(w, sym, args)?;
        let mut types = List::new();
        for p in &sig.params {
            self.at = p.span;
            let coherent = p.decl.is_some_and(|d| memory_of(&ast, d).0);
            self.check_coherent(w, coherent, p.ty)?;
            types.push(self.ty(w, p.ty)?);
        }
        // Whether a struct carries semantics can only be seen when its fields are known.
        self.finish_structs(w)?;
        let has_varyings = !matches!(
            e.stage,
            Stage::Compute | Stage::RayGeneration | Stage::Amplification
        );

        let mut uniforms: List<Option<GlobalId>> = List::new();
        let mut ios = List::new();
        let mut params = List::new();
        for (p, &ty) in sig.params.iter().zip(&types) {
            let (io, asked, note) = match p.decl {
                Some(d) => (
                    io_of_decl(w, &ast, d),
                    ast.has(d, Word::Uniform),
                    self.note_of_decl(w, sym, &ast, d, p.ty)?,
                ),
                None => (None, false, None),
            };
            let named = io.is_some_and(|io| !io.semantic.is_none());
            let is_bound = self.is_bound(ty);
            let is_written = matches!(p.pass, Pass::Out | Pass::InOut) && !is_bound;
            let mut is_uniform = asked || is_bound;
            let has_no_place = !is_uniform && !has_varyings && !named && !self.has_semantics(ty);
            let name = text!("{}", w.name(p.name));
            if is_written && (is_uniform || has_no_place) {
                w.diags.push(
                    Diag::new(
                        Severity::Error,
                        WRITTEN,
                        p.span,
                        text!("the host sets '{name}', so the entry point cannot write it"),
                    )
                    .help("remove 'out' or 'inout', and write the result to a buffer"),
                );
                is_uniform = true;
            } else if has_no_place {
                w.diags.push(
                    Diag::warning(
                        38040,
                        p.span,
                        text!("'{name}' has no semantic, so it is treated as 'uniform'"),
                    )
                    .help("write 'uniform' if the host provides the value"),
                );
                is_uniform = true;
            }
            if !is_uniform {
                params.push(EntryParam::Varying(ios.len() as u32));
                ios.push((io, note));
                uniforms.push(None);
                continue;
            }
            let memory = p.decl.map(|d| memory_of(&ast, d));
            let (coherent, memory_words) = memory.unwrap_or_default();
            let g = self.module.globals.push(Global {
                format: p.decl.map_or(Format::UNKNOWN, |d| format_of(w, &ast, d)),
                coherent,
                memory_words,
                exchange: None,
                name: p.name,
                ty,
                kind: GlobalKind::Param,
                space: self.param_space(ty),
                init: None,
                bindings: List::new(),
                io: None,
                entry: Some(id),
                note,
                span: p.span,
            });
            params.push(EntryParam::Uniform(g));
            uniforms.push(Some(g));
        }
        let setup = self.setup(w, e, &types)?;
        Ok(Open {
            setup,
            uniforms,
            varyings: ios,
            params,
            threads,
            result: self.note_of_decl(w, sym, &ast, decl, sig.result)?,
        })
    }
    /// Adds an entry point that only descriptions of the program mention.
    pub(crate) fn entry_without_code(&mut self, w: &World, e: Entry) {
        let span = match w.terms.get(e.func) {
            Term::Ref { sym, .. } => w.syms[sym].span,
            _ => Span::NONE,
        };
        let mut body = Builder::new(&[]);
        body.emit(Op::Return, 0, &[], &[]);
        let result = self.void();
        let func = self.module.funcs.push(Func {
            name: e.name,
            params: List::new(),
            result,
            result_io: None,
            body: body.finish(),
            inline: Inline::Free,
            span,
        });
        self.module.entries.push(EntryPoint {
            func,
            stage: e.stage,
            name: e.name,
            threads: [Count::Known(1); 3],
            early_depth: false,
            wide_indices: false,
            setup: Setup::default(),
            params: List::new(),
            note: None,
        });
    }
    /// Copies the function of the entry point that is open.
    pub(crate) fn entry(&mut self, w: &mut World, e: Entry) -> Res<()> {
        let Some(open) = self.open_entry.clone() else {
            return Ok(());
        };
        let Term::Ref { sym, .. } = w.terms.get(e.func) else {
            return Ok(());
        };
        let instance = Instance::new(e.func, List::new());
        let Some(mut f) = self.copy(w, &instance, &open.uniforms)? else {
            return Ok(());
        };
        for (p, (io, note)) in f.params.iter_mut().zip(open.varyings) {
            p.io = io;
            p.note = note;
            p.patch = self.patch_of(note);
        }
        let ast = w.ast_of(sym);
        let decl = w.syms[sym].decl;
        f.name = w.syms[sym].name;
        f.result_io = io_of_decl(w, &ast, decl);
        let func = self.module.funcs.push(f);
        // A function that it calls can ask for this too, so what the entry point needs decides and not its attribute.
        let need = w.need_of(sym)?;
        let wide = Cap::find("spvShader64BitIndexingEXT");
        let wide_indices = wide.is_some_and(|c| w.need(need).mentions(c));
        self.module.entries.push(EntryPoint {
            func,
            stage: e.stage,
            name: e.name,
            threads: open.threads,
            early_depth: e.stage == Stage::Fragment
                && (ast.attr(decl, w.attrs.early_depth).is_some()
                    || w.stage_word(sym, "early_fragment_tests")),
            wide_indices,
            setup: open.setup,
            params: open.params,
            note: open.result,
        });
        Ok(())
    }
    /// Notes what the declaration of a function says about its parameters and its result, for a function that runs beside an entry point.
    pub(crate) fn exchanged(
        &mut self,
        w: &mut World,
        s: Sym,
        args: ListId,
        f: &mut Func<Mono>,
    ) -> Res<()> {
        let ast = w.ast_of(s);
        let sig = w.sig(s)?;
        let sig = w.fill_sig(sig, args)?;
        for (p, d) in f.params.iter_mut().zip(&sig.params) {
            if let Some(decl) = d.decl {
                p.io = io_of_decl(w, &ast, decl);
                p.note = self.note_of_decl(w, s, &ast, decl, d.ty)?;
                p.patch = self.patch_of(p.note);
            }
        }
        f.name = w.syms[s].name;
        f.result_io = io_of_decl(w, &ast, w.syms[s].decl);
        Ok(())
    }
    pub(crate) fn threads(&mut self, w: &mut World, s: Sym, args: ListId) -> Res<[Count; 3]> {
        let ast = w.ast_of(s);
        let mut out = [Count::Known(1); 3];
        let Some(m) = ast.attr(w.syms[s].decl, w.attrs.numthreads) else {
            for (axis, o) in out.iter_mut().enumerate() {
                if let Some((n, e, around)) = w.local_size(s, axis)? {
                    self.at = w.ast_of(around).expr_spans[e];
                    *o = self.thread_count(w, n, args, self.at)?.unwrap_or(*o);
                }
            }
            return Ok(out);
        };
        for (o, &a) in out.iter_mut().zip(ast.args(m.args)) {
            self.at = ast.expr_spans[a];
            let n = w.thread_count(s, a)?;
            let at = w.sources.first_word(m.span);
            *o = self.thread_count(w, n, args, at)?.unwrap_or(*o);
        }
        Ok(out)
    }
    /// `at` is what says how many threads there are. `None` if that has been reported as wrong.
    fn thread_count(
        &mut self,
        w: &mut World,
        n: ThreadCount,
        args: ListId,
        at: Span,
    ) -> Res<Option<Count>> {
        let v = match n {
            ThreadCount::Value(v) => w.fill(v, args)?,
            ThreadCount::Constant(t) => {
                let g = self.global(w, t)?;
                return Ok(match self.module.types.get(self.module.globals[g].ty) {
                    Type::Scalar(Scalar::I32 | Scalar::U32) => Some(Count::Constant(g, at)),
                    _ => {
                        w.diags.push(Diag::unsupported(
                            self.at,
                            "a number of threads from a specialization constant that does not have 32 bits",
                        ));
                        None
                    }
                });
            }
            ThreadCount::Number(n) => {
                return Ok(Some(Count::Constant(self.numbered(w, n, at), at)));
            }
        };
        if v.is_error() {
            return Ok(None);
        }
        Ok(match self.number(w, Some(v))? {
            n if n > 0 => Some(Count::Known(n as u32)),
            n => {
                w.diags.push(wrong_thread_count(at, self.at, n));
                None
            }
        })
    }
    /// A specialization constant that the source knows only by its number.
    fn numbered(&mut self, w: &mut World, n: u32, at: Span) -> GlobalId {
        let kind = GlobalKind::Specialization(n);
        if let Some((g, _)) = self.module.globals.iter().find(|(_, g)| g.kind == kind) {
            return g;
        }
        let ty = self.module.types.scalar(Scalar::I32);
        let one = Const::Scalar(Scalar::I32, 1);
        self.module.globals.push(Global {
            format: Format::UNKNOWN,
            coherent: false,
            memory_words: MemoryWords::default(),
            exchange: None,
            name: w.names.add("local_size"),
            ty,
            kind,
            space: Space::Private,
            init: Some(self.module.consts.add(one)),
            bindings: List::new(),
            io: None,
            entry: None,
            note: None,
            span: at,
        })
    }

    /// Lets each entry point compute the initial values that are not constant, before anything else runs.
    pub(crate) fn compute_starts(&mut self) {
        self.pass_exchanged();
        for e in self.module.entries.ids() {
            let e = &mut self.module.entries[e];
            if e.stage == Stage::Geometry {
                e.setup.takes = e.setup.takes.or(Some(Primitive::Triangle));
            }
        }
        if self.starts.is_empty() {
            return;
        }
        // The function for what a patch has only once runs on its own on some targets.
        for f in self.module.roots() {
            let used = self.reached_globals(f);
            let mut calls: List<(GlobalId, FuncId)> = List::new();
            let mut done: List<GlobalId> = List::new();
            for s in self.starts.clone() {
                if used.contains(&s.global) {
                    self.order_start(s.global, &mut done, &mut calls);
                }
            }
            if calls.is_empty() {
                continue;
            }
            let body = self.with_starts(f, &calls);
            self.module.funcs[f].body = body;
        }
    }
    /// Adds the initial value of a variable after those that it needs.
    fn order_start(
        &self,
        g: GlobalId,
        done: &mut List<GlobalId>,
        calls: &mut List<(GlobalId, FuncId)>,
    ) {
        if done.contains(&g) {
            return;
        }
        done.push(g);
        let Some(f) = self
            .starts
            .iter()
            .find(|s| s.global == g)
            .and_then(|s| s.func)
        else {
            return;
        };
        for &needed in self.reached_globals(f).iter() {
            self.order_start(needed, done, calls);
        }
        calls.push((g, f));
    }
    /// The variables that a function or something that it calls uses.
    pub(crate) fn reached_globals(&self, f: FuncId) -> slag_base::Set<GlobalId> {
        let mut out = slag_base::Set::new();
        let mut funcs = slag_base::Set::new();
        funcs.insert(f);
        let mut i = 0;
        while i < funcs.len() {
            let body = &self.module.funcs[*funcs.at(i)].body;
            for &id in body.order.as_slice() {
                if body.insts[id].op.names_function() {
                    funcs.insert(FuncId(body.insts[id].data));
                }
                for c in body.args(id).iter().filter_map(|v| v.as_const()) {
                    self.globals_in(c, &mut out);
                }
            }
            i += 1;
        }
        out
    }
    pub(crate) fn globals_in(&self, c: ConstId, out: &mut slag_base::Set<GlobalId>) {
        match self.module.consts.get(c) {
            Const::Global(g) => _ = out.insert(*g),
            Const::Composite(_, items) | Const::Calc { args: items, .. } => {
                items.iter().for_each(|&i| self.globals_in(i, out));
            }
            _ => {}
        }
    }
    fn with_starts(&mut self, f: FuncId, calls: &[(GlobalId, FuncId)]) -> Body<Mono> {
        let old = self.module.funcs[f].body.clone();
        let types: List<TypeId> = old.params().iter().map(|v| old.values[v]).collect();
        let mut b = Builder::new(&types);
        for &(g, init) in calls {
            let ty = self.module.globals[g].ty;
            let v = b.val(Op::Call, init.0, &[], ty);
            let at = self.module.global_addr(g);
            b.emit(Op::Store, 0, &[at, v], &[]);
        }
        let mut c = Copier::new(&old, b);
        for (i, v) in old.params().iter().enumerate() {
            let new = c.out.param(i);
            c.map(v, new);
        }
        c.region_insts(old.root, &mut Same);
        c.out.finish()
    }
}

/// A variable that stands for a parameter of each entry point that uses it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Exchanged {
    global: GlobalId,
    mode: Mode,
    /// What it says about the primitive that a geometry shader receives.
    primitive: Option<Primitive>,
}

impl Expansion {
    /// Gives each entry point a parameter for every variable that stands for one because of the word `in` or `out`.
    /// Functions go on using the variable, which gets its value at the start and gives it at the end.
    fn pass_exchanged(&mut self) {
        if self.exchanged.is_empty() {
            return;
        }
        for e in self.module.entries.ids() {
            let f = self.module.entries[e].func;
            let used = self.reached_globals(f);
            let mine = self.exchanged.iter().filter(|x| used.contains(&x.global));
            let mine: List<Exchanged> = mine.copied().collect();
            if mine.is_empty() {
                continue;
            }
            let old = self.module.funcs[f].body.clone();
            let mut types: List<TypeId> = old.params().iter().map(|v| old.values[v]).collect();
            let own = types.len();
            for &Exchanged {
                global: g,
                mode,
                primitive,
            } in &mine
            {
                let Global {
                    ty, name, io, note, ..
                } = self.module.globals[g].clone();
                // With this, passes find the input again when a function asks for it at another place.
                _ = self.module.globals[g].io.get_or_insert_default();
                types.push(match mode {
                    Mode::In => ty,
                    _ => self.module.types.ptr(ty, Space::Local),
                });
                let entry = &mut self.module.entries[e];
                entry
                    .params
                    .push(EntryParam::Varying(types.len() as u32 - 1));
                entry.setup.takes = entry.setup.takes.or(primitive);
                self.module.funcs[f].params.push(Param {
                    name,
                    mode,
                    io,
                    note,
                    variable: Some(g),
                    patch: None,
                });
            }
            let mut c = Copier::new(&old, Builder::new(&types));
            for (i, v) in old.params().iter().enumerate() {
                let new = c.out.param(i);
                c.map(v, new);
            }
            let mut finish = Finish(List::new());
            for (
                i,
                &Exchanged {
                    global: g, mode, ..
                },
            ) in mine.iter().enumerate()
            {
                let (at, p) = (self.module.global_addr(g), c.out.param(own + i));
                if mode == Mode::In {
                    c.out.emit(Op::Store, 0, &[at, p], &[]);
                } else {
                    finish.0.push((at, p, self.module.globals[g].ty));
                }
            }
            c.region_insts(old.root, &mut finish);
            self.module.funcs[f].body = c.out.finish();
        }
    }
}

/// Copies without a change, except that each way out gives the values of variables first.
struct Finish(List<(Val, Val, TypeId)>);
impl Edit<Mono, Mono> for Finish {
    fn ty(&mut self, t: TypeId) -> TypeId {
        t
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, i: InstId) -> bool {
        if c.src.insts[i].op == Op::Return {
            for &(from, to, ty) in &self.0 {
                let v = c.out.val(Op::Load, 0, &[from], ty);
                c.out.emit(Op::Store, 0, &[to, v], &[]);
            }
        }
        false
    }
}

/// Copies without a change.
struct Same;
impl Edit<Mono, Mono> for Same {
    fn ty(&mut self, t: TypeId) -> TypeId {
        t
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, _: &mut Copier<'_, Mono, Mono>, _: InstId) -> bool {
        false
    }
}

/// How another stage or the hardware exchanges a variable outside of functions, as `in` and `out` say.
fn exchange_of(w: &World, s: Sym, ast: &Ast, d: DeclId) -> Option<Mode> {
    let is_exchanged = matches!(w.kind(s), Kind::Global | Kind::Block) && is_parameter(w, s);
    match (ast.has(d, Word::In), ast.has(d, Word::Out)) {
        (true, false) if is_exchanged => Some(Mode::In),
        (false, true) if is_exchanged => Some(Mode::Out),
        _ => None,
    }
}

/// The number that `layout(location = 1)` gives to a variable.
fn location_of(w: &mut World, s: Sym, ast: &Ast, d: DeclId) -> Res<u32> {
    let mut found = 0;
    for m in ast.mods(d) {
        if m.kind == ModKind::Layout && w.name(m.name) == "location" {
            found = w.numbers(s, ast, m)?.first().copied().unwrap_or(0);
        }
    }
    Ok(found)
}

/// Whether the host provides a variable.
fn is_parameter(w: &World, s: Sym) -> bool {
    w.kind(s) == Kind::Block
        || w.kind(s) == Kind::Global
            && !w.has(s, flag::STATIC | flag::SHARED)
            && w.owner(s).is_none()
}

/// Loads the values of parameters that have become variables, before the first instruction of the function.
pub(crate) fn load_uniforms(
    r: &mut Replace<'_>,
    c: &mut Copier<'_, Generic, Mono>,
    uniforms: &[Option<GlobalId>],
) {
    for (v, g) in c.src.params().iter().zip(uniforms) {
        if let &Some(g) = g {
            let at = r.x.module.global_addr(g);
            let ty = r.x.module.globals[g].ty;
            let x = c.out.val(Op::Load, 0, &[at], ty);
            c.map(v, x);
        }
    }
}
