//! Says why a value is not known while compiling, and which constants wait for the shader.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Loc, Set, Text, text};
use slag_ir::{Effect, Op, Sym, Term, TermId};
use slag_syntax::ExprId;

/// Which argument of the library's texture type says how shaders use it. Reading is 0.
const TEXTURE_ACCESS: usize = 5;

/// Where a value comes from that is only known later, and what the user can do about it.
struct Cause {
    note: Text,
    help: Option<Text>,
}

impl Fx<'_> {
    /// Reports a value that has to be known while compiling and is not.
    pub(crate) fn not_constant(&mut self, n: NodeId) -> Res<()> {
        if self.is_refused(n)? {
            return Ok(());
        }
        let what = "the value of this expression has to be known while compiling";
        let mut d = Diag::error(39999, self.span(n), what);
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            let span = self.span(n);
            let (at, cause) = match self.t.nodes[n].kind {
                NodeKind::Local(l) => (self.t.locals[l].span, self.unknown_local(l)),
                NodeKind::Global(t) => match self.w.terms.get(t) {
                    Term::Ref { sym, .. } => (self.w.syms[sym].span, self.w.unknown_global(sym)),
                    _ => continue,
                },
                NodeKind::Cast(a) if self.is_float_constant(a) => {
                    let (v, t) = (self.written_float(a), self.show(self.ty(n)));
                    let note = text!("'{t}' has no value for {v}");
                    (span, Some(Cause { note, help: None }))
                }
                NodeKind::Call { .. } | NodeKind::Access { .. } => {
                    let note = "functions are not called while compiling".into();
                    (span, Some(Cause { note, help: None }))
                }
                _ => {
                    open.extend(self.t.operands(n).rev());
                    continue;
                }
            };
            // Looking for all of them would say the same thing several times.
            if let Some(c) = cause {
                d = d.note(at, c.note);
                d.help.extend(c.help);
                break;
            }
        }
        self.report(d);
        Ok(())
    }
    /// Whether a value is missing because of a mistake that has been reported where it is, here or in a constant that is used.
    fn is_refused(&mut self, n: NodeId) -> Res<bool> {
        let mut used = List::new();
        if self.has_mistake(n, &mut used)? {
            return Ok(true);
        }
        let mut seen = Set::new();
        while let Some(s) = used.pop() {
            if self.w.circles.contains(&s) {
                return Ok(true);
            }
            if !seen.insert(s) {
                continue;
            }
            let Some(e) = self.w.decl(s).init else {
                continue;
            };
            let mut fx = Fx::for_decl(self.w, s)?;
            let n = fx.aside(|fx| fx.value(e))?;
            if fx.has_mistake(n, &mut used)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Looks for a mistake in one expression, and collects the constants that it uses.
    fn has_mistake(&mut self, n: NodeId, used: &mut List<Sym>) -> Res<bool> {
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            self.w.meter.work(1);
            match self.t.nodes[n].kind {
                _ if self.is_error(n) => return Ok(true),
                NodeKind::Local(l) => open.extend(self.t.locals[l].init),
                NodeKind::Global(t) => {
                    if let Term::Ref { sym, .. } = self.w.terms.get(t)
                        && self.w.is_constant(sym)
                        && !self.w.has(sym, flag::LIBRARY)
                    {
                        used.push(sym);
                    }
                }
                NodeKind::Op {
                    op: Op::Div | Op::Rem,
                    args,
                    ..
                } => {
                    let divisor = self.t.args(args)[1];
                    let value = self.fold(divisor)?;
                    if value.and_then(|v| self.w.terms.as_int(v)) == Some(0) {
                        return Ok(true);
                    }
                    open.extend(self.t.operands(n));
                }
                _ => open.extend(self.t.operands(n)),
            }
        }
        Ok(false)
    }
    /// Reports a length that would need the conversion of a floating-point number that the host sets.
    pub(crate) fn is_rounded_by_host(&mut self, n: NodeId) -> bool {
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            if let NodeKind::Cast(a) = self.t.nodes[n].kind
                && let NodeKind::Global(t) = self.t.nodes[a].kind
                && let Term::Ref { sym, .. } = self.w.terms.get(t)
                && !self.w.is_countable(self.ty(a))
                && self.w.is_specialized(sym)
            {
                let name = text!("{}", self.w.sym_name(sym));
                let d = Diag::error(
                    38041,
                    self.span(n),
                    text!("'{name}' is not an integer, so no length can follow from it"),
                );
                let d = d.note(self.w.syms[sym].span, text!("'{name}' is declared here"));
                self.report(d.help(text!("give '{name}' the type 'int' or 'uint'")));
                return true;
            }
            open.extend(self.t.operands(n).rev());
        }
        false
    }
    fn unknown_local(&mut self, l: LocalId) -> Option<Cause> {
        let v = self.t.locals[l];
        let name = self.w.name(v.name);
        if v.value.is_some() {
            return None;
        }
        Some(match (v.pass, v.init) {
            (Some(_), _) => Cause {
                note: text!("'{name}' is a parameter, and its value comes with each call"),
                help: Some(text!(
                    "make it a generic parameter, such as 'let {name} : int', if every call knows the value"
                )),
            },
            (None, None) => Cause {
                note: text!("'{name}' can change while the function runs"),
                help: Some(text!("declare '{name}' with 'const' if it never changes")),
            },
            (None, Some(_)) => Cause {
                note: text!("the value of '{name}' is calculated when the function runs"),
                help: None,
            },
        })
    }
    /// Reports a value that decides something before generic arguments and other modules are known. `what` needs it.
    pub(crate) fn not_known_here(&mut self, code: u32, e: ExprId, value: TermId, what: &str) {
        let at = self.ast.expr_spans[e];
        if let Some(u) = self.w.disputed_in(value, Loc::NONE) {
            // About a zero on the right side of a division nothing is left to say.
            if !u.divides_by_zero() {
                let what = text!("{what} has to be the same on every target");
                self.error(code, at, what);
            }
            return;
        }
        let on = match self.w.terms.is_late(value) {
            true => "a constant of another module",
            false => "generic arguments",
        };
        self.error(code, at, text!("{what} cannot depend on {on}"));
    }
}

impl World {
    /// Reports a constant outside of functions whose value depends on something that only exists while the shader runs.
    pub(crate) fn check_is_fixed(&mut self, s: Sym, checked: &Checked) -> Res<()> {
        let is_constant = self.kind(s) == Kind::Global
            && self.has(s, flag::STATIC)
            && self.has(s, flag::CONST)
            && self.owner(s).is_none()
            && !self.has(s, flag::LOCAL | flag::LIBRARY);
        let Some(value) = checked.value.filter(|_| is_constant) else {
            return Ok(());
        };
        if self.written_value(s)?.is_some() {
            return Ok(());
        }
        let t = &checked.tree;
        let Some(n) = self.waits_for_shader(t, value)? else {
            return Ok(());
        };
        let name = self.sym_name(s);
        let what =
            text!("the constant '{name}' has a value that is only known when the shader runs");
        let mut d = Diag::error(31226, self.syms[s].span, what);
        let part = t.nodes[n];
        let used = match part.kind {
            NodeKind::Global(g) | NodeKind::Call { func: g, .. } => self.head(g),
            NodeKind::Access { member, .. } => self.head(member),
            _ => None,
        };
        if let Some((used, _)) = used {
            match self.kind(used) {
                Kind::Global | Kind::Block => {
                    let at = self.syms[used].span;
                    d = match self.unknown_global(used) {
                        Some(c) => d.note(at, c.note),
                        None => d,
                    };
                }
                Kind::Subscript => d = d.note(part.span, "this is read when the shader runs"),
                _ => {
                    let name = self.sym_name(used);
                    let why = text!(
                        "'{name}' runs with the shader and can read other values than its arguments"
                    );
                    d = d.note(part.span, why);
                }
            }
        }
        self.diags
            .push(d.help("remove 'const' to calculate the value each time the shader starts"));
        Ok(())
    }
    /// The first part of a value that needs a running shader.
    fn waits_for_shader(&mut self, t: &Tree, value: NodeId) -> Res<Option<NodeId>> {
        let mut open = List::from([value]);
        while let Some(n) = open.pop() {
            let Node { kind, ty, .. } = t.nodes[n];
            // The host binds a resource once for all threads, so another name for it is as good as the parameter.
            if self.is_handle(ty, &mut Set::new())? && self.is_part_of_parameter(t, n) {
                continue;
            }
            let is_free = match kind {
                NodeKind::Global(g) => match self.terms.get(g) {
                    Term::Ref { sym, .. } => self.is_specialized(sym) || self.is_constant(sym),
                    _ => true,
                },
                NodeKind::Call { func, args } | NodeKind::Access { member: func, args } => {
                    self.uses_arguments_only(func, t.args(args), t)?
                }
                _ => true,
            };
            if !is_free {
                return Ok(Some(n));
            }
            open.extend(t.operands(n).rev());
        }
        Ok(None)
    }
    /// Whether a value selects something out of a variable that the host sets.
    fn is_part_of_parameter(&self, t: &Tree, mut n: NodeId) -> bool {
        loop {
            match t.nodes[n].kind {
                NodeKind::Field { base, .. } | NodeKind::Super(base) | NodeKind::Deref(base) => {
                    n = base;
                }
                NodeKind::Global(g) => {
                    let Term::Ref { sym, .. } = self.terms.get(g) else {
                        return false;
                    };
                    return !self.has(sym, flag::STATIC | flag::SHARED);
                }
                _ => return false,
            }
        }
    }
    /// Whether all of a value are textures, samplers and buffers. What a constant buffer holds is data.
    fn is_handle(&mut self, t: TermId, inside: &mut Set<TermId>) -> Res<bool> {
        if let Some((elem, _)) = self.as_array(t) {
            return self.is_handle(elem, inside);
        }
        let Some((s, args)) = self.head(t) else {
            return Ok(false);
        };
        if let Some(&magic) = self.magic.get(&s) {
            let word = self.name(magic).split(' ').next().unwrap_or("");
            return Ok(matches!(
                word,
                "structured" | "bytes" | "sampler" | "texture"
            ));
        }
        if self.kind(s) != Kind::Struct || !inside.insert(t) || self.struct_base(s)?.is_some() {
            return Ok(false);
        }
        let fields = self.fields_of(s)?;
        for &f in fields.iter() {
            let t = self.type_of(f)?;
            let t = self.fill(t, args)?;
            if !self.is_handle(t, inside)? {
                return Ok(false);
            }
        }
        Ok(!fields.is_empty())
    }
    /// Whether what a function gives follows from its arguments. A function of the program can read anything, unless it says that it does not.
    pub(crate) fn uses_arguments_only(
        &mut self,
        func: TermId,
        args: &[NodeId],
        t: &Tree,
    ) -> Res<bool> {
        let (Term::Ref { sym, .. } | Term::Proj { req: sym, .. }) = self.terms.get(func) else {
            return Ok(true);
        };
        match self.kind(sym) {
            Kind::Ctor | Kind::Property => return Ok(true),
            Kind::Subscript => return Ok(false),
            _ => {}
        }
        if !self.has(sym, flag::LIBRARY) {
            return Ok(self.has_attr(sym, self.attrs.read_none) || self.is_defined_outside(sym));
        }
        let needs_threads =
            |op: Op| op.effect() == Effect::Writes || matches!(op, Op::Wave | Op::SystemValue);
        let op = self.ops.get(&sym).map(|&(op, _)| op);
        let writable = |a: &NodeId| self.is_writable(t.nodes[*a].ty);
        Ok(!op.is_some_and(needs_threads) && !args.iter().any(writable))
    }
    /// Whether shaders can write to what a resource holds.
    pub(crate) fn is_writable(&self, t: TermId) -> bool {
        let Some((s, args)) = self.head_read(t) else {
            return false;
        };
        let magic = self.magic.get(&s).map_or("", |&m| self.name(m));
        match magic.split_once(' ') {
            Some(("structured" | "bytes", access)) => !access.starts_with("ro"),
            _ if magic == "texture" => {
                let access = self.terms.list(args).get(TEXTURE_ACCESS);
                access.and_then(|&a| self.terms.as_int(a)) != Some(0)
            }
            _ => false,
        }
    }
    fn unknown_global(&mut self, s: Sym) -> Option<Cause> {
        let name = self.sym_name(s);
        let fixed = || Some(text!("a 'static const' variable has a value that is known"));
        Some(match () {
            _ if self.is_specialized(s) => Cause {
                note: text!("the host sets '{name}' when it makes a pipeline, which is later"),
                help: fixed(),
            },
            _ if self.has(s, flag::SHARED) => Cause {
                note: text!("'{name}' is memory that the threads of a group share"),
                help: fixed(),
            },
            _ if !self.has(s, flag::STATIC) => Cause {
                note: text!("the host sets '{name}' when the shader runs"),
                help: fixed(),
            },
            _ if !self.is_constant(s) => Cause {
                note: text!("'{name}' can change while the shader runs"),
                help: Some(text!(
                    "declare '{name}' with 'static const' if it never changes"
                )),
            },
            _ => Cause {
                note: text!("the value of '{name}' is calculated when the shader runs"),
                help: None,
            },
        })
    }
}
