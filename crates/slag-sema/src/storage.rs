//! What the type of a variable asks of its memory, and the variables that cannot give it.
//!
//! A resource has no bytes, an array without a length has no end, and the place of a parameter block has no address.
//! All of them are fine where the host provides the memory. Most other variables cannot hold them.

use crate::check::Fx;
use crate::qualifiers::word_of;
use crate::shader_types::Role;
use crate::world::*;
use slag_base::{Diag, Set, Span, Text, list, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};
use slag_syntax::{Ast, ExprId, ModKind, Word};

/// Everything about a type that decides which variables can have it.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Storage {
    /// Something in it consists of bytes.
    pub has_data: bool,
    /// Something in it is a resource that the host binds. Blocks are not counted here.
    pub has_resource: bool,
    pub has_block: bool,
    /// A search for hits or a part of a work graph is in it, which has no size in bytes either, although every variable can hold one.
    pub has_search: bool,
    /// A place where the shader puts the vertices or primitives that it makes is in it. Only a parameter of the entry point is such a place.
    pub has_outlet: bool,
    /// An array without a length is at its end, so only the memory around it knows its size.
    pub is_unsized: bool,
    /// Why two values cannot lie next to each other, as in an array or in a buffer.
    pub alone: Option<Alone>,
}

/// What two values of a type would need to lie next to each other. It also counts when only a constant buffer leads to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Alone {
    /// The host binds each block at a place of its own.
    Block,
    /// Nobody knows where the second value would begin.
    Endless,
}

/// How values of a type are kept, without regard to what is in them.
pub(crate) enum Kept {
    Data,
    Search,
    Outlet,
    Resource,
    /// A resource with this content, which the program uses like a variable.
    Constants(TermId),
    Block,
    Array(TermId, TermId),
    Fields(Sym, ListId),
}

impl World {
    pub(crate) fn kept(&mut self, t: TermId) -> Kept {
        if let Some((elem, len)) = self.as_array(t) {
            return Kept::Array(elem, len);
        }
        let Some((sym, args)) = self.head(t) else {
            return Kept::Data;
        };
        if self.is_given_by_host(t) {
            return Kept::Resource;
        }
        let Some(&magic) = self.magic.get(&sym) else {
            return match self.kind(sym) {
                Kind::Struct | Kind::Block => Kept::Fields(sym, args),
                _ => Kept::Data,
            };
        };
        match self.name(magic).split(' ').next().unwrap_or("") {
            "cbuffer" | "tbuffer" => match self.terms.list(args).first() {
                Some(&content) => Kept::Constants(content),
                None => Kept::Resource,
            },
            "block" => Kept::Block,
            "storage" | "structured" | "bytes" | "sampler" | "texture" | "subpass" | "accel"
            | "counter" | "dynamic" => Kept::Resource,
            "ray_query" | "hit_object" | "node" => Kept::Search,
            "outlet" => Kept::Outlet,
            _ => Kept::Data,
        }
    }
    /// Whether a type stands for something that only the host can make. Its parts do not count.
    ///
    /// Upstream has no such rule for what one pass hands on to the next one, and for a parameter block.
    pub(crate) fn is_from_outside(&mut self, t: TermId) -> bool {
        match self.kept(t) {
            Kept::Constants(_) => true,
            Kept::Resource => &*self.magic_of(t) != "subpass",
            _ => false,
        }
    }
    /// Whether a value of this type is a search for hits, or an array of them.
    pub(crate) fn is_search(&mut self, t: TermId) -> bool {
        match self.kept(t) {
            Kept::Array(elem, _) => self.is_search(elem),
            kept => matches!(kept, Kept::Search),
        }
    }
    /// What the memory for a value of this type has to be. What depends on generic parameters counts as data.
    pub(crate) fn storage(&mut self, t: TermId) -> Res<Storage> {
        let mut found = Storage::default();
        match self.kept(t) {
            Kept::Data => {
                found.has_data = true;
                return Ok(found);
            }
            Kept::Fields(..) if let Some(&known) = self.storages.get(&t) => return Ok(known),
            _ => {}
        }
        let reads = self.partial_reads;
        // Buffers can lead to types that contain the same buffer again, and structs to the same struct very often, so each type is looked at once.
        let mut seen = Set::new();
        let mut open = list![(t, false)];
        while let Some((part, is_behind)) = open.pop() {
            if !seen.insert((part, is_behind)) {
                continue;
            }
            self.meter.work(1);
            match self.kept(part) {
                Kept::Data => found.has_data |= !is_behind,
                Kept::Search => found.has_search |= !is_behind,
                Kept::Outlet => found.has_outlet |= !is_behind,
                Kept::Resource => found.has_resource |= !is_behind,
                Kept::Constants(content) => {
                    found.has_resource |= !is_behind;
                    open.push((content, true));
                }
                Kept::Block => {
                    found.has_block |= !is_behind;
                    found.alone.get_or_insert(Alone::Block);
                }
                Kept::Array(elem, len) => {
                    if len == TermId::UNSIZED {
                        found.is_unsized |= !is_behind;
                        found.alone = Some(Alone::Endless);
                    }
                    open.push((elem, is_behind));
                }
                Kept::Fields(..) if self.is_endless(part)? => {}
                // `extern struct A = B;` is another name for `B`, unless the program has a better one.
                Kept::Fields(sym, args)
                    if self.kind(sym) == Kind::Struct && self.decl(sym).ty.is_some() =>
                {
                    let ty = self.type_of(sym)?;
                    open.push((self.fill(ty, args)?, is_behind));
                }
                Kept::Fields(sym, args) => {
                    let base = self.struct_base(sym)?;
                    let fields = self.fields_of(sym)?;
                    for f in base.into_iter().chain(fields) {
                        let ty = self.type_of(f)?;
                        open.push((self.fill(ty, args)?, is_behind));
                    }
                }
            }
        }
        if matches!(self.kept(t), Kept::Fields(..))
            && (self.partial_reads == reads || self.is_at_rest())
        {
            self.storages.insert(t, found);
        }
        Ok(found)
    }
    /// Whether a value of this type contains a texture, buffer, sampler or something else without a size in bytes.
    pub fn holds_resources(&mut self, t: TermId) -> Res<bool> {
        let s = self.storage(t)?;
        Ok(s.has_resource || s.has_block || s.has_search)
    }
}

/// A variable, and what its declaration says about its memory.
pub(crate) struct Variable {
    pub name: Text,
    pub at: Span,
    pub ty: TermId,
    /// The host, the caller or the struct around it has the memory.
    pub is_given: bool,
    /// Its type is that of its initial value, whose declaration has been checked.
    pub is_inferred: bool,
}

/// Why nothing can be an array or a buffer of values.
fn reason(alone: Alone) -> &'static str {
    match alone {
        Alone::Block => "the host binds each parameter block by itself",
        Alone::Endless => "the size of an element is not known",
    }
}

impl World {
    /// Reports a type that does not fit to where the variable is.
    pub(crate) fn check_memory(&mut self, v: &Variable) -> Res<()> {
        let (name, ty) = (&v.name, v.ty);
        // A user who knows that the size of the elements is missing does not have to hear it about the array again.
        let mut is_reported = false;
        if let Some((elem, len)) = self.as_array(ty)
            && let Some(alone) = self.storage(elem)?.alone
        {
            is_reported = len != TermId::UNSIZED;
            let elem_name = self.show(elem);
            let what = text!(
                "'{name}' cannot be an array of '{elem_name}', because {}",
                reason(alone)
            );
            let help = match alone {
                Alone::Block => {
                    "declare one variable for each block, or put the arrays into one block"
                }
                Alone::Endless if self.is_unsized_array(elem) => {
                    "only the first length of an array can be left out, as in 'x[][4]'"
                }
                Alone::Endless => "give the array at the end of the elements a length",
            };
            self.diags.push(Diag::error(30028, v.at, what).help(help));
        }
        // An array takes its length from the initial value, also when only the caller knows it. Everything else has been reported there.
        let is_copy = v.is_inferred && self.as_array(ty).is_some();
        if !v.is_given && !is_reported && !is_copy && self.storage(ty)?.is_unsized {
            let ty_name = self.show(ty);
            let what = text!("'{name}' needs memory, but the size of '{ty_name}' is not known");
            let help = match self.as_array(ty) {
                Some(_) => "give the array a length",
                None => {
                    "give the array at its end a length, or use a pointer to a value that the host has"
                }
            };
            self.diags.push(Diag::error(30071, v.at, what).help(help));
        }
        if v.is_inferred {
            return Ok(());
        }
        if let Some(elem) = self.stored_in_buffer(ty)
            && let Some(alone) = self.storage(elem)?.alone
        {
            let elem = self.show(elem);
            let what = text!(
                "the buffer '{name}' cannot have elements of the type '{elem}', because {}",
                reason(alone)
            );
            let help = match alone {
                Alone::Block => {
                    "leave the block out of the elements, and store its data in the buffer"
                }
                Alone::Endless => {
                    "give the array a length, or make a buffer of what is in the array"
                }
            };
            self.diags.push(Diag::error(30031, v.at, what).help(help));
        }
        self.check_content(v)
    }
    /// The elements of a structured buffer, or of an array of them.
    fn stored_in_buffer(&self, t: TermId) -> Option<TermId> {
        let Term::Ref { sym, args } = self.terms.get(self.innermost(t)) else {
            return None;
        };
        let is_buffer = self
            .magic
            .get(&sym)
            .is_some_and(|&m| self.name(m).starts_with("structured "));
        self.terms.list(args).first().copied().filter(|_| is_buffer)
    }
    /// Reports an array without a length in a buffer whose size has to be known.
    ///
    /// Resources do not stay in the buffer, so there may be such an array of them.
    fn check_content(&mut self, v: &Variable) -> Res<()> {
        let k = &self.known;
        let buffers = [k.constant_buffer, k.texture_buffer, k.parameter_block];
        let Some(content) = self.first_arg(self.innermost(v.ty), &buffers) else {
            return Ok(());
        };
        if !self.storage(content)?.is_unsized {
            return Ok(());
        }
        let Some((field, elem)) = self.open_end(content)? else {
            return Ok(());
        };
        if !self.storage(elem)?.has_data {
            return Ok(());
        }
        let elem = self.show(elem);
        let help = "give it a length, or put the values into a 'StructuredBuffer'";
        let d = match field {
            Some(f) => {
                let (name, at) = (self.sym_name(f), self.syms[f].span);
                let what = text!(
                    "'{name}' needs a length, because the size of the buffer that it is in has to be known"
                );
                Diag::error(31215, at, what).note(
                    v.at,
                    text!("this buffer holds an array of '{elem}' that has no end"),
                )
            }
            None => {
                let what = text!(
                    "'{}' cannot hold '{elem}[]', because the size of such a buffer has to be known",
                    v.name
                );
                Diag::error(31215, v.at, what).note(v.at, "this buffer has no end")
            }
        };
        self.diags.push(d.help(help));
        Ok(())
    }
    /// The array without a length at the end of a type: the field that is it, if it is one, and its elements.
    fn open_end(&mut self, t: TermId) -> Res<Option<(Option<Sym>, TermId)>> {
        let (mut t, mut field) = (t, None);
        loop {
            if let Some((elem, len)) = self.as_array(t) {
                return Ok((len == TermId::UNSIZED).then_some((field, elem)));
            }
            let Kept::Fields(sym, args) = self.kept(t) else {
                return Ok(None);
            };
            let last = self.fields_of(sym)?.last().copied();
            let Some(last) = last.or(self.struct_base(sym)?) else {
                return Ok(None);
            };
            let ty = self.type_of(last)?;
            t = self.fill(ty, args)?;
            field = Some(last);
        }
    }
    /// Reports a variable of a struct that has no end, although something follows it.
    fn check_end(&mut self, s: Sym, t: TermId) -> Res<()> {
        let parent = self.syms[s].parent;
        let fields = self.written_fields(parent);
        let Some(&last) = fields.last().filter(|&&last| last != s) else {
            return Ok(());
        };
        if !self.storage(t)?.is_unsized {
            return Ok(());
        }
        let what = text!(
            "'{}' has to be the last variable, because its size is not known",
            self.sym_name(s)
        );
        let help = text!(
            "move it behind '{}', or give the array a length",
            self.sym_name(last)
        );
        self.diags
            .push(Diag::error(30070, self.syms[s].span, what).help(help));
        Ok(())
    }
    /// The same for the struct that another one inherits from, whose variables come first.
    pub(crate) fn check_end_of_base(&mut self, s: Sym) -> Res<()> {
        if self.kind(s) != Kind::Struct || self.written_fields(s).is_empty() {
            return Ok(());
        }
        let Some(base) = self.struct_base(s)? else {
            return Ok(());
        };
        let t = self.type_of(base)?;
        if self.has(s, flag::LIBRARY) || !self.storage(t)?.is_unsized {
            return Ok(());
        }
        let (name, t) = (self.sym_name(s), self.show(t));
        let what = text!(
            "'{name}' cannot have variables of its own, because the size of its base '{t}' is not known"
        );
        let d = Diag::error(30070, self.syms[base].span, what)
            .token(self.base_token(base))
            .help(text!(
                "make '{t}' the type of the last variable of '{name}' instead"
            ));
        self.diags.push(d);
        Ok(())
    }
    /// Reports `Optional` around something that has no value to put there when there is none.
    ///
    /// Gives back whether the type can be used.
    pub(crate) fn check_optional(&mut self, t: TermId, at: Span, token: Span) -> Res<bool> {
        let Some(inner) = self.wrong_optional(t)? else {
            return Ok(true);
        };
        let inner = self.show(inner);
        let what = text!("'Optional' cannot hold '{inner}', because a resource cannot be absent");
        self.diags.push(
            Diag::error(30902, at, what)
                .token(token)
                .help("pass a 'bool' next to the resource that says whether to use it"),
        );
        Ok(false)
    }
    /// What the `Optional` holds that [`World::check_optional`] reports, also when it is the element of an array.
    fn wrong_optional(&mut self, mut t: TermId) -> Res<Option<TermId>> {
        while let Some((element, _)) = self.as_array(t) {
            t = element;
        }
        match self.optional_content(t) {
            Some(inner) if self.holds_resources(inner)? || self.storage(inner)?.has_outlet => {
                Ok(Some(inner))
            }
            _ => Ok(None),
        }
    }
    /// The type that the values of a declared variable, parameter or result have to get.
    ///
    /// Where the declaration has reported the type, each value would only say the same once more.
    pub(crate) fn type_for_values(&mut self, t: TermId) -> Res<TermId> {
        Ok(match self.wrong_optional(t)? {
            Some(_) => TermId::ERROR,
            None => t,
        })
    }
    fn check_written(&mut self, ast: &Ast, e: ExprId, t: TermId) -> Res<bool> {
        self.check_optional(t, ast.expr_spans[e], ast.expr_tokens[e])
    }
    /// Checks the types that a declaration gives to variables, parameters and results.
    pub(crate) fn check_usable_types(&mut self, s: Sym) -> Res<()> {
        let data = self.syms[s];
        if data.flags & (flag::LIBRARY | flag::MADE) != 0 {
            return Ok(());
        }
        let ast = self.ast_of(s);
        let decl = ast.decls[data.decl];
        match data.kind {
            Kind::Field | Kind::Global => {
                let t = self.type_of(s)?;
                if self.terms.has_error(t) {
                    return Ok(());
                }
                if let Some(e) = decl.ty
                    && !(self.check_written(&ast, e, t)?
                        && self.check_kept(t, data.span, data.span))
                {
                    return Ok(());
                }
                self.check_variable(s, t, decl.ty.is_none())?;
            }
            Kind::Block => {
                let ty = self.block_type(s)?;
                self.check_memory(&Variable {
                    name: self.block_name(s).into(),
                    at: decl.name_span,
                    ty,
                    is_given: true,
                    is_inferred: false,
                })?;
            }
            Kind::Property => {
                let sig = self.sig(s)?;
                let t = self.sig_table[sig].result;
                if let Some(e) = decl.ty.filter(|_| !self.terms.has_error(t))
                    && self.check_written(&ast, e, t)?
                {
                    self.check_kept(t, ast.expr_spans[e], ast.expr_tokens[e]);
                }
            }
            Kind::Func | Kind::Ctor | Kind::Subscript => {
                let sig = self.sig(s)?;
                let sig = self.sig_table[sig].clone();
                for p in &sig.params {
                    self.check_param(&ast, p)?;
                }
                if let Some(e) = decl.ty.filter(|_| data.kind != Kind::Ctor)
                    && self.check_written(&ast, e, sig.result)?
                {
                    self.check_kept(sig.result, ast.expr_spans[e], ast.expr_tokens[e]);
                }
            }
            Kind::Struct => self.check_end_of_base(s)?,
            _ => {}
        }
        Ok(())
    }
    fn check_variable(&mut self, s: Sym, ty: TermId, is_inferred: bool) -> Res<()> {
        let data = self.syms[s];
        let is_field = data.kind == Kind::Field;
        // A `static` variable belongs to the program, also when its type is that of something that the host has.
        let is_own = self.has(s, flag::STATIC);
        self.check_memory(&Variable {
            name: self.sym_name(s).into(),
            at: data.span,
            ty,
            is_given: is_field || self.is_parameter(s),
            is_inferred: is_inferred && !is_own,
        })?;
        match is_field {
            true => self.check_end(s, ty),
            false => self.check_static(s, ty),
        }
    }
    /// Whether the host gives a variable outside of functions its value.
    fn is_parameter(&self, s: Sym) -> bool {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        let is_exchanged = ast.has(d, Word::In) || ast.has(d, Word::Out);
        !is_exchanged && !self.has(s, flag::STATIC | flag::SHARED) && self.owner(s).is_none()
    }
    fn check_param(&mut self, ast: &Ast, p: &Param) -> Res<()> {
        let Some(d) = p.decl else {
            return Ok(());
        };
        if let Some(e) = ast.decls[d].ty
            && !self.check_written(ast, e, p.ty)?
        {
            return Ok(());
        }
        let is_input = matches!(self.role_of(p.ty), Some(Role::Input(_)));
        // The host gives the values of uniform parameters, and it has none of these.
        if !is_input || p.pass != Pass::In || ast.has(d, Word::Uniform) {
            self.check_kept(p.ty, p.span, p.span);
        }
        // The caller knows the length of an array, but not that of one inside of a struct.
        if self.as_array(p.ty).is_none() && self.storage(p.ty)?.is_unsized {
            let (name, t) = (self.name(p.name), self.show(p.ty));
            let what = text!(
                "the parameter '{name}' cannot have the type '{t}', because its size is not known"
            );
            self.diags.push(
                Diag::error(30072, p.span, what)
                    .help("pass a pointer to it, or only the parts that the function needs"),
            );
        }
        Ok(())
    }
    /// Checks the type of a local variable. `has_init` says whether something is copied into it.
    pub(crate) fn check_local(&mut self, v: &Variable, is_static: bool, has_init: bool) -> Res<()> {
        let is_input = matches!(self.role_of(v.ty), Some(Role::Input(_)));
        if (!is_input || is_static || !has_init) && !self.check_kept(v.ty, v.at, v.at) {
            return Ok(());
        }
        if is_static && self.storage(v.ty)?.has_outlet {
            self.report_shared_outlet(&v.name, v.at, "static");
            return Ok(());
        }
        self.check_memory(v)
    }
    /// Reports a variable that is there for longer than one call and holds a place for vertices or primitives.
    ///
    /// Whoever writes to such a place has to know the parameter behind it, and a call can only say that of its own arguments.
    fn report_shared_outlet(&mut self, name: &str, at: Span, word: &str) {
        let what = text!(
            "'{name}' cannot be '{word}', because only parameters and local variables lead to what the shader gives to the next stage"
        );
        self.diags.push(
            Diag::error(30089, at, what).help("pass it to the functions that need it instead"),
        );
    }
    /// The same for a variable outside of functions, if it is one. Gives back whether there was something to report.
    fn reports_shared_outlet(&mut self, s: Sym, t: TermId) -> Res<bool> {
        let word = match (self.has(s, flag::SHARED), self.has(s, flag::STATIC)) {
            (true, _) => "groupshared",
            (false, true) => "static",
            (false, false) => return Ok(false),
        };
        let is_wrong = self.storage(t)?.has_outlet;
        if is_wrong {
            let (name, at) = (Text::from(self.sym_name(s)), self.syms[s].span);
            self.report_shared_outlet(&name, at, word);
        }
        Ok(is_wrong)
    }
    /// Whether all functions of a shader share a variable and can change it.
    fn is_shared_by_functions(&self, s: Sym) -> bool {
        let is_outside = matches!(
            self.kind(self.syms[s].parent),
            Kind::Module | Kind::Namespace
        );
        // A push constant is wrong by itself, which has been reported.
        is_outside
            && self.has(s, flag::STATIC)
            && !self.has(s, flag::CONST)
            && !self.has_attr(s, self.attrs.push_constant)
    }
    /// Whether a `static` variable can hold the resources of this type.
    ///
    /// Each target has a way to choose between textures or buffers of one kind while the shader runs, but not between other resources.
    pub(crate) fn can_be_chosen(&self, t: TermId) -> bool {
        let kind = self.kind_of_resource(self.innermost(t));
        matches!(&*kind, "texture" | "sampler" | "structured" | "bytes")
    }
    /// Reports a `static` variable that has no memory because of what the finished program makes of its type.
    pub fn check_static_in_program(&mut self, s: Sym, t: TermId) -> Res<()> {
        let declared = self.type_of(s)?;
        let is_late = self.terms.is_late(declared);
        if (is_late || self.terms.has_params(declared)) && self.reports_shared_outlet(s, t)? {
            return Ok(());
        }
        if !is_late || !self.is_shared_by_functions(s) {
            return Ok(());
        }
        let storage = self.storage(t)?;
        let holds = storage.has_resource || storage.has_block;
        let (code, why) = match storage.is_unsized {
            true => (30074, "whose size is not known"),
            false if holds && !self.can_be_chosen(t) => {
                (30089, "which holds a resource that no variable can keep")
            }
            false => return Ok(()),
        };
        let (name, shown) = (self.sym_name(s), self.show(t));
        let what =
            text!("the program makes '{shown}' a type {why}, so '{name}' cannot be 'static'");
        let mut d = Diag::error(code, self.syms[s].span, what)
            .help("remove 'static', so that it is a parameter that the host sets");
        if let Some((made, _)) = self.head(self.innermost(t))
            && !self.has(made, flag::LIBRARY)
        {
            d = d.note(
                self.syms[made].span,
                "this is what the program uses for the type",
            );
        }
        self.diags.push(d);
        Ok(())
    }
    /// Reports a variable that all functions of a shader share, if there is no memory for what it would hold.
    fn check_static(&mut self, s: Sym, t: TermId) -> Res<()> {
        if self.reports_shared_outlet(s, t)? {
            return Ok(());
        }
        let storage = self.storage(t)?;
        let holds = storage.has_resource || storage.has_block;
        if !self.is_shared_by_functions(s) || !holds || storage.is_unsized {
            return Ok(());
        }
        if self.can_be_chosen(t) {
            self.check_shared_resource(s);
            return Ok(());
        }
        let elem = self.innermost(t);
        let is_struct = matches!(self.kept(elem), Kept::Fields(..));
        let (code, why) = match storage.has_resource {
            true if is_struct => (30076, "has a resource in it"),
            true => (
                30076,
                "is not a resource that a shader can choose while it runs",
            ),
            false => (30088, "is only a place where the host binds something"),
        };
        let (name, elem) = (text!("{}", self.sym_name(s)), self.show(elem));
        let what = text!("'{name}' cannot be a 'static' variable, because '{elem}' {why}");
        let help = match is_struct {
            true => {
                "pass it to the functions that need it, or make a 'static' variable of each part"
            }
            false => {
                "remove 'static' and let the host bind it, or pass it to the functions that need it"
            }
        };
        let mut d = Diag::error(code, self.syms[s].span, what).help(help);
        if self.decl(s).init.is_none() && self.word_about_sharing(s).is_none() {
            let at = self.syms[s].span;
            d = d.note(at, "without 'static' it is a parameter that the host sets");
        }
        self.diags.push(d);
        Ok(())
    }
    /// Reports words that speak of memory that threads share. A resource in a `static` variable is a choice that each thread makes for itself.
    fn check_shared_resource(&mut self, s: Sym) {
        let Some((word, at)) = self.word_about_sharing(s) else {
            return;
        };
        let what = text!(
            "'{}' cannot be '{word}', because each thread has its own copy of a resource in a 'static' variable",
            self.sym_name(s)
        );
        let d = Diag::error(56017, self.syms[s].span, what)
            .label(at, "this is about memory that threads share")
            .help(text!("remove '{word}'"));
        self.diags.push(d);
    }
    fn word_about_sharing(&self, s: Sym) -> Option<(&'static str, Span)> {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        ast.mods(d).iter().find_map(|m| {
            let word = match m.kind {
                ModKind::Word(w @ Word::GroupShared) => w,
                _ => word_of(m)?,
            };
            Some((word.text(), m.span))
        })
    }
    /// What the library calls a resource. Buffers whose number of elements changes and textures with a sampler consist of two resources, so they have other names here.
    fn kind_of_resource(&self, t: TermId) -> Text {
        let word = self.magic_of(t);
        let mut parts = word.split(' ');
        let first = parts.next().unwrap_or("");
        let is_double = match first {
            "structured" => parts.any(|p| matches!(p, "append" | "consume")),
            "texture" => self.is_combined_texture(t),
            _ => false,
        };
        match is_double {
            true => text!("two"),
            false => Text::from(first),
        }
    }
}

impl Fx<'_> {
    /// The same for an `Optional` that an expression makes.
    pub(crate) fn can_be_absent(&mut self, optional: TermId, span: Span) -> Res<bool> {
        if self.quiet {
            return Ok(true);
        }
        let token = self.token_of(span);
        self.w.check_optional(optional, span, token)
    }
}
