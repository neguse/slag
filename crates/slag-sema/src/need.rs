//! What declarations need from the target, and whether that agrees with what they say.
//!
//! `[require(...)]` says what a declaration needs. Without it, a function needs what its body uses.
//! Library functions are not looked into, because they say it.

use crate::access::Access;
use crate::uses::{Cases, Use, What, uses_of, uses_of_type};
use crate::world::*;
use slag_base::{Diag, List, Loc, Map, Set, Shared, Span, Text, text};
use slag_ir::{Cap, Lack, Lang, Need, Offer, Rule, Stage, Sym, System, Term, TermId, listed};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ExprId, ModKind, Modifier};

/// Code whose needs are being added up.
#[derive(Clone, Copy)]
enum Place {
    /// All of a function, or the type of a variable.
    Decl(Sym),
    /// One case of a switch.
    Case(Sym),
}

impl Place {
    fn function(self) -> Sym {
        match self {
            Place::Decl(s) | Place::Case(s) => s,
        }
    }
}

// Facts.

impl World {
    pub fn need(&self, id: NeedId) -> &Need {
        self.need_table.at(id.0 as usize)
    }
    fn add_need(&mut self, n: Need) -> NeedId {
        NeedId(self.need_table.intern(n) as u32)
    }
    /// What a declaration needs to be used.
    pub fn need_of(&mut self, s: Sym) -> Res<NeedId> {
        if self.ignores_needs {
            return Ok(NeedId(0));
        }
        loop {
            if let Some(&Some(id)) = self.needs.get(&s) {
                return Ok(id);
            }
            match self.has_body(s) {
                true => self.find_needs(s)?,
                false => self.store_need(s)?,
            }
        }
    }
    /// Whether what the declaration needs depends on what other functions need.
    pub(crate) fn has_body(&self, s: Sym) -> bool {
        let is_function = matches!(
            self.kind(s),
            Kind::Func | Kind::Ctor | Kind::Get | Kind::Set | Kind::RefGet
        );
        is_function && !self.has(s, flag::LIBRARY)
    }
    fn store_need(&mut self, s: Sym) -> Res<()> {
        self.meter.work(4);
        self.check(|| 0)?;
        let need = self.remember(|w| w.find_need(s))?;
        let id = self.add_need(need);
        self.needs.insert(s, Some(id));
        Ok(())
    }
    /// Answers for a function and all that it calls.
    ///
    /// Functions that call each other need the same things, so each group of them is answered as one, after all that they call.
    /// The groups come from Tarjan's algorithm. It has its own stack, because programs can have long chains of calls.
    fn find_needs(&mut self, root: Sym) -> Res<()> {
        struct Open {
            sym: Sym,
            callees: List<Sym>,
            next: usize,
            /// The first of the functions without an answer that this one leads to.
            low: usize,
        }
        let mut numbers: Map<Sym, usize> = Map::new();
        let mut path: List<Open> = List::new();
        let mut waiting: List<Sym> = List::new();
        let mut enter = Some(root);
        loop {
            if let Some(sym) = enter.take() {
                let low = numbers.len();
                numbers.insert(sym, low);
                waiting.push(sym);
                path.push(Open {
                    sym,
                    callees: self.callees(sym)?,
                    next: 0,
                    low,
                });
            }
            let Some(top) = path.last_mut() else {
                return Ok(());
            };
            if let Some(&c) = top.callees.get(top.next) {
                top.next += 1;
                if !matches!(self.needs.get(&c), Some(Some(_))) {
                    match numbers.get(&c) {
                        Some(&n) => top.low = top.low.min(n),
                        None => enter = Some(c),
                    }
                }
                continue;
            }
            let Some(done) = path.pop() else {
                return Ok(());
            };
            if let Some(caller) = path.last_mut() {
                caller.low = caller.low.min(done.low);
            }
            if done.low == numbers[&done.sym] {
                let start = waiting.iter().rposition(|&s| s == done.sym);
                let group = waiting.split_off(start.unwrap_or(0));
                if group.len() == 1 && !done.callees.contains(&done.sym) {
                    self.store_need(done.sym)?;
                } else if let Err(e) = self.find_common_needs(&group) {
                    // What is stored for them until now is only a part.
                    for &s in &group {
                        self.needs.insert(s, None);
                    }
                    return Err(e);
                }
            }
        }
    }
    /// Answers for functions that call each other: starts with nothing, and goes on until no answer changes.
    fn find_common_needs(&mut self, group: &[Sym]) -> Res<()> {
        let places: Map<Sym, usize> = group.iter().copied().zip(0..).collect();
        let mut callers: List<List<usize>> = group.iter().map(|_| List::new()).collect();
        for (i, &s) in group.iter().enumerate() {
            self.needs.insert(s, Some(NeedId(0)));
            for c in self.callees(s)? {
                if let Some(&c) = places.get(&c) {
                    callers[c].push(i);
                }
            }
        }
        let mut open: List<usize> = (0..group.len()).collect();
        let mut is_open: List<bool> = group.iter().map(|_| true).collect();
        while let Some(i) = open.pop() {
            is_open[i] = false;
            self.meter.work(4);
            self.check(|| 0)?;
            // Only the final answers are worth a message.
            let messages = self.diags.len();
            let found = self.find_need(group[i])?;
            self.diags.truncate(messages);
            let old = self.need_of(group[i])?;
            // An answer never gets smaller, so this comes to an end.
            let new = self.need(old).and(&found);
            let new = self.add_need(new);
            if new == old {
                continue;
            }
            self.needs.insert(group[i], Some(new));
            for &c in &callers[i] {
                if !is_open[c] {
                    is_open[c] = true;
                    open.push(c);
                }
            }
        }
        for &s in group {
            self.remember(|w| w.find_need(s))?;
        }
        Ok(())
    }
    /// The functions whose needs count for a function.
    fn callees(&mut self, s: Sym) -> Res<List<Sym>> {
        let mut out = List::new();
        let uses = self.body_uses(s)?;
        let mut open: List<&Use> = uses.iter().collect();
        while let Some(u) = open.pop() {
            let callee = match &u.what {
                What::Decl(f) => *f,
                What::Default(f, i) => self.default_function(*f, *i)?,
                What::Start(part) => match self.start_function(*part)? {
                    Some(f) => f,
                    None => continue,
                },
                What::Choice(c) => {
                    open.extend(c.bodies.iter().flat_map(|b| b.1.iter()));
                    continue;
                }
                What::Asked(_) | What::Word(..) => continue,
            };
            if self.has_body(callee) {
                out.push(callee);
            }
        }
        Ok(out)
    }
    fn find_need(&mut self, s: Sym) -> Res<Need> {
        match self.kind(s) {
            _ if self.has_body(s) => {
                let used = self.used_need(s)?;
                match self.made.get(&s) {
                    // A value belongs to the code around it, which is compared as a whole.
                    Some(Made::Default(..) | Made::Init(_) | Made::Start(_)) => Ok(used),
                    _ => self.compare_with_declared(s, used),
                }
            }
            Kind::Func
            | Kind::Ctor
            | Kind::Get
            | Kind::Set
            | Kind::RefGet
            | Kind::Struct
            | Kind::Class
            | Kind::Enum
            | Kind::Interface
            | Kind::Extension
            | Kind::Subscript
            | Kind::Property => self.declared_need(s),
            Kind::Base => {
                let t = self.type_of(s)?;
                match self.head(t) {
                    Some((base, _)) => {
                        let id = self.need_of(base)?;
                        Ok(self.need(id).clone())
                    }
                    None => Ok(Need::default()),
                }
            }
            Kind::Global | Kind::Field | Kind::Bits => {
                let t = self.type_of(s)?;
                let mut need = Need::default();
                let mut uses = uses_of_type(self, t, self.syms[s].span);
                if self.kind(s) == Kind::Global
                    && let Some(owner) = self.owner(s)
                {
                    // Whoever names a static member also names its type.
                    uses.push(Use::new(What::Decl(owner), self.syms[s].span));
                }
                self.add_uses(&mut need, &uses, Place::Decl(s))?;
                Ok(need)
            }
            Kind::Module => Ok(united(&self.own_requires(s))),
            _ => Ok(Need::default()),
        }
    }
    /// The capabilities in each `[require]` of a declaration, also those that no target has together.
    pub(crate) fn own_requires(&self, s: Sym) -> List<Need> {
        let d = &self.syms[s];
        let mut out = List::new();
        if d.kind == Kind::Module {
            let module = self.units[d.unit].module;
            for (_, u) in self.units.iter().filter(|(_, u)| u.module == module) {
                for d in of_kind(&u.ast, DeclKind::ModuleName) {
                    self.requires_of(&u.ast, d, &mut out);
                }
            }
        } else if d.flags & flag::MADE == 0 {
            self.requires_of(&self.units[d.unit].ast, d.decl, &mut out);
        }
        out
    }
    fn requires_of(&self, ast: &Ast, d: DeclId, out: &mut List<Need>) {
        for m in ast.mods(d).iter().filter(|m| m.kind == ModKind::Attribute) {
            if m.name == self.attrs.require {
                out.push(self.required_by(ast, m));
            } else if m.name == self.attrs.indexing_64 {
                out.push(Need::named("spvShader64BitIndexingEXT"));
            }
        }
    }
    fn required_by(&self, ast: &Ast, m: &Modifier) -> Need {
        let names = ast.args(m.args).iter().filter_map(|&e| match ast.exprs[e] {
            Expr::Name(n) => Cap::find(self.name(n)),
            _ => None,
        });
        names.fold(Need::default(), |all, c| all.and(&c.need()))
    }
    /// What the attributes say, together with those of everything around the declaration.
    pub fn declared_need(&mut self, s: Sym) -> Res<Need> {
        let mut out = Need::default();
        let mut at = s;
        while !at.is_none() {
            let mut own = match self.kind(at) {
                Kind::Module => {
                    let id = self.need_of(at)?;
                    self.need(id).clone()
                }
                _ => united(&self.own_requires(at)),
            };
            if self.kind(at) == Kind::Class {
                // Only code on the host can count the references to an object.
                own = own.and(&Need::named("cpu_host_cpp"));
                if own.is_impossible() {
                    return Ok(own);
                }
            }
            out = out.and_where_possible(&own);
            at = self.syms[at].parent;
        }
        Ok(match self.stage_of(s) {
            Some(stage) if !out.is_empty() => out.and(&Need::of_stage(stage)),
            _ => out,
        })
    }
    /// The function belongs to a value.
    fn has_this(&self, s: Sym) -> bool {
        self.owner(s).is_some() && !self.has(s, flag::STATIC) && self.kind(s) != Kind::Ctor
    }
    /// What the parameters and the body of a function need, and the type that it belongs to.
    fn used_need(&mut self, s: Sym) -> Res<Need> {
        let mut need = Need::default();
        let place = Place::Decl(s);
        let around = self.uses_around(s)?;
        let uses = match self.hides_body(s) {
            true => Shared::default(),
            false => self.body_uses(s)?,
        };
        self.add_uses(&mut need, &uses, place)?;
        self.add_uses(&mut need, &around, place)?;
        Ok(need)
    }
    /// What everybody can see of a requirement: the words before it and the types of its parameters.
    fn promised_need(&mut self, s: Sym) -> Res<Need> {
        let declared = self.declared_need(s)?;
        if !declared.is_empty() || !self.has_default_body(s) {
            return Ok(declared);
        }
        let around = self.uses_around(s)?;
        let mut need = Need::default();
        // What is wrong here is reported for the requirement itself.
        let messages = self.diags.len();
        self.add_uses(&mut need, &around, Place::Decl(s))?;
        self.diags.truncate(messages);
        Ok(need)
    }
    /// Whether an interface of the program has a body for one of its methods.
    pub(crate) fn has_default_body(&self, s: Sym) -> bool {
        self.has_body(s)
            && !self.has(s, flag::MADE)
            && self.kind(self.syms[s].parent) == Kind::Interface
            && self.decl(s).body.is_some()
    }
    /// The types of the fields of a struct and of those that it inherits, with the bases themselves, as far as anybody has read them.
    pub(crate) fn types_of_parts(&self, s: Sym) -> List<TermId> {
        let mut out = List::new();
        let mut at = Some(s);
        while let Some(s) = at.take().filter(|_| out.len() < 1000) {
            for &part in self.children_of(s) {
                let is_part = match self.kind(part) {
                    Kind::Field => !self.has(part, flag::STATIC),
                    Kind::Base => true,
                    _ => false,
                };
                let Some(&Fact::Done(t)) = self.types.get(&part).filter(|_| is_part) else {
                    continue;
                };
                let above = self.head_read(t).map(|(above, _)| above);
                if self.kind(part) == Kind::Base {
                    let above = above.filter(|&a| self.kind(a) == Kind::Struct);
                    if above.is_none() {
                        continue;
                    }
                    at = above;
                }
                out.push(t);
            }
        }
        out
    }
    /// What a function uses outside of its body: the types of its parameters, and the type that it belongs to.
    fn uses_around(&mut self, s: Sym) -> Res<List<Use>> {
        let mut out = List::new();
        let sig = self.sig(s)?;
        for p in self.sig_table[sig].params.iter() {
            out.extend(uses_of_type(self, p.ty, p.span));
        }
        if self.has_this(s)
            && let Some(owner) = self.owner(s)
            && matches!(
                self.kind(owner),
                Kind::Struct | Kind::Class | Kind::Enum | Kind::Interface
            )
        {
            out.push(Use::new(What::Decl(owner), self.syms[s].span));
        }
        Ok(out)
    }
    /// What the body of a function uses. Bodies are checked before anybody asks what they need, except for those that nobody wrote and those of the modules in [`World::left_out`].
    pub(crate) fn body_uses(&mut self, s: Sym) -> Res<Shared<List<Use>>> {
        if !self.uses.contains_key(&s) {
            if self.has(s, flag::MADE) || self.is_lambda(s) {
                self.check_body(s)?;
            } else if self.left_out.contains(&self.module_of(s)) {
                let checked = self.fact(|w| {
                    let checked = w.check_body(s)?;
                    // The tree of a wrong body has holes, and only the messages tell that.
                    Ok(checked.filter(|_| !w.diags.has_errors()))
                })?;
                if checked.is_some() {
                    self.read_ahead.insert(s, checked);
                }
            }
        }
        Ok(self.uses.get(&s).cloned().unwrap_or_default())
    }
    /// Keeps what a body uses, because its tree is not kept.
    pub(crate) fn record_uses(&mut self, s: Sym, checked: &crate::tree::Checked) -> Res<()> {
        // A program whose needs do not matter still asks when its variables start.
        if !self.has(s, flag::LIBRARY) {
            let mut uses = List::new();
            if self.kind(s) == Kind::Ctor && !self.has(s, flag::MADE) {
                let sig = self.sig(s)?;
                let made = self.head_read(self.sig_table[sig].this_type);
                let made = made.map(|(sym, _)| sym);
                if let Some(made) =
                    made.filter(|&m| matches!(self.kind(m), Kind::Struct | Kind::Class))
                {
                    let base = self.struct_base(made)?;
                    for part in base.into_iter().chain(self.fields_of(made)?) {
                        uses.push(Use::new(What::Start(part), self.syms[part].span));
                    }
                }
            }
            uses.extend(uses_of(self, checked));
            self.uses.insert(s, Shared::new(uses));
        }
        Ok(())
    }
    /// What a body needs according to what it uses, whatever the function says about itself.
    pub fn need_of_body(&mut self, s: Sym) -> Res<Need> {
        let Some(checked) = self.check_body(s)? else {
            return Ok(Need::default());
        };
        let uses = uses_of(self, &checked);
        let mut need = Need::default();
        self.add_uses(&mut need, &uses, Place::Decl(s))?;
        Ok(need)
    }
    fn need_of_use(&mut self, u: &Use, place: Place) -> Res<Need> {
        Ok(match &u.what {
            _ if self.is_overlooked(u) => Need::default(),
            What::Decl(s) => {
                let id = self.need_of(*s)?;
                self.need(id).clone()
            }
            What::Asked(s) => self.promised_need(*s)?,
            What::Default(s, i) => {
                let made = self.default_function(*s, *i)?;
                let id = self.need_of(made)?;
                self.need(id).clone()
            }
            What::Start(part) => match self.start_function(*part)? {
                Some(made) => {
                    let id = self.need_of(made)?;
                    self.need(id).clone()
                }
                None => Need::default(),
            },
            What::Word(_, cap) => cap.need(),
            What::Choice(c) => self.need_of_choice(c, place)?,
        })
    }
    /// Adds up what several things need.
    fn add_uses(&mut self, sum: &mut Need, uses: &[Use], place: Place) -> Res<()> {
        for u in uses {
            let need = self.need_of_use(u, place)?;
            let both = sum.and(&need);
            if both.is_impossible() && !sum.is_impossible() && !need.is_impossible() {
                self.report_conflict(u, &need, sum, place)?;
            }
            *sum = both;
        }
        Ok(())
    }
    /// What a switch needs over all targets: for each of them what the case for it needs.
    fn need_of_choice(&mut self, c: &Cases, place: Place) -> Res<Need> {
        let f = place.function();
        // What the function says limits only the switches directly in it.
        let require = match place {
            Place::Decl(f) => {
                let own = self.own_requires(f);
                match own.iter().all(Need::is_impossible) {
                    true => own.into_iter().next(),
                    false => Some(united(&own)),
                }
            }
            Place::Case(_) => None,
        };
        let mut sum = Need::default();
        let mut bodies: List<Option<Need>> = c.bodies.iter().map(|_| None).collect();
        let mut told: List<Span> = List::new();
        // `default` stands for what the others leave.
        let named = c.labels.iter().filter(|l| l.cap.is_some());
        for l in named.chain(c.labels.iter().filter(|l| l.cap.is_none())) {
            let case = match l.cap {
                Some(cap) => {
                    let need = cap.need();
                    if let Some(r) = &require {
                        let reaches = |n: &Need| !r.and(n).is_impossible();
                        let written = l.written.map(Cap::need).unwrap_or_default();
                        if reaches(&written) {
                            if !reaches(&need) {
                                continue;
                            }
                        } else if !told.contains(&l.span) {
                            told.push(l.span);
                            self.report_unreachable_case(l.span, cap, f, r);
                        }
                    }
                    need
                }
                None => {
                    let all = require.clone().unwrap_or_else(|| Need::named("any_target"));
                    match c.by_stage {
                        true => all.stages_beyond(&sum),
                        false => all.targets_beyond(&sum),
                    }
                }
            };
            let i = l.case as usize;
            let body = match &bodies[i] {
                Some(b) => b.clone(),
                None => {
                    let mut b = Need::default();
                    self.add_uses(&mut b, &c.bodies[i].1, Place::Case(f))?;
                    bodies[i] = Some(b.clone());
                    b
                }
            };
            let both = case.and(&body);
            if both.is_impossible() && !body.is_impossible() {
                self.report_wrong_case(f, c.bodies[i].0, l.span, &case, &body);
            }
            match sum.or_weaker(&both, c.by_stage) {
                Ok(n) => sum = n,
                Err(earlier) => self.report_case_conflict(l.span, l.cap, &both, &earlier),
            }
        }
        Ok(sum)
    }
    /// The needs of a function are what it says, if everybody can see that. Otherwise both what it says and what it uses.
    fn compare_with_declared(&mut self, s: Sym, used: Need) -> Res<Need> {
        let declared = self.declared_need(s)?;
        if declared.is_empty() || declared.is_impossible() {
            return Ok(if declared.is_empty() { used } else { declared });
        }
        let both = used.and(&declared);
        if self.access_of(s) != Access::Public {
            return Ok(both);
        }
        if used.is_impossible() {
            self.report_torn(s)?;
        } else if let Err(lack) = declared.allows(&used, false) {
            self.report_lack(s, &lack)?;
        }
        Ok(declared)
    }
}

/// One `[require]` after the other is a choice. One that is wrong in itself is reported where it stands and does not count.
fn united(all: &[Need]) -> Need {
    let possible = all.iter().filter(|n| !n.is_impossible());
    possible.fold(Need::default(), |sum, n| sum.or(n))
}

/// The part of an expression whose name says what it uses.
fn named_part(ast: &Ast, mut e: ExprId) -> ExprId {
    while let Expr::Call { func: inner, .. }
    | Expr::New { ty: inner, .. }
    | Expr::Generic { base: inner, .. }
    | Expr::Paren(inner) = ast.exprs[e]
    {
        e = inner;
    }
    e
}

/// The declarations of a file that have no name of their own, such as those that carry the attributes of the module.
pub(crate) fn of_kind(ast: &Ast, kind: DeclKind) -> impl Iterator<Item = DeclId> {
    let all = ast.root.map(|r| ast.members(ast.decls[r].members));
    let all = all.unwrap_or_default().iter().copied();
    all.filter(move |&d| ast.decls[d].kind == kind)
}

// Checks.

impl World {
    /// Compares what the declarations of a module say about capabilities with each other and with their bodies.
    ///
    /// The bodies of the module and of those that it imports have to be checked before.
    pub fn check_needs(&mut self, m: ModuleId) -> Res<()> {
        if self.ignores_needs {
            return Ok(());
        }
        self.compare_needs(m)?;
        self.soften_overlooked(m, |w| w.compare_needs(m))?;
        self.fulfilled.clear();
        Ok(())
    }
    fn compare_needs(&mut self, m: ModuleId) -> Res<()> {
        let all: List<Sym> = self
            .syms
            .iter()
            .filter(|(s, d)| {
                !s.is_none() && d.flags & flag::MADE == 0 && self.units[d.unit].module == m
            })
            .map(|(s, _)| s)
            .collect();
        for s in all {
            self.need_of(s)?;
            match self.kind(s) {
                Kind::Extension => self.check_extension(s, s)?,
                Kind::Func
                | Kind::Ctor
                | Kind::Get
                | Kind::Set
                | Kind::RefGet
                | Kind::Subscript
                | Kind::Property
                    if self.kind(s) == Kind::Ctor || !self.has(s, flag::STATIC) =>
                {
                    let around = |k: Kind| k == Kind::Extension || k.is_type();
                    if let Some(e) = self.enclosing(self.syms[s].parent, around)
                        && self.kind(e) == Kind::Extension
                    {
                        self.check_extension(s, e)?;
                    }
                }
                Kind::Base => self.check_inheritance(s)?,
                _ => {}
            }
        }
        for (own, asked) in self.fulfilled.clone() {
            self.check_fulfilled(own, asked)?;
        }
        Ok(())
    }
    /// An extension, and each member of it, has to be possible somewhere where the extended type is.
    fn check_extension(&mut self, s: Sym, extension: Sym) -> Res<()> {
        let own = self.own_requires(s);
        let own = united(&own);
        let target = self.type_of(extension)?;
        if own.is_empty() {
            return Ok(());
        }
        let Some((t, _)) = self.head(target) else {
            return Ok(());
        };
        let of = self.need_of(t)?;
        let of = self.need(of).clone();
        if !own.is_impossible() && !of.is_impossible() && own.and(&of).is_impossible() {
            let what = match s == extension {
                true => Text::from("this extension"),
                false => text!("'{}'", self.title(s)),
            };
            let name = self.title(t);
            let d = Diag::error(
                36100,
                self.sources.first_word(self.syms[s].span),
                text!(
                    "{what} is only for {}, which '{name}' excludes",
                    own.places()
                ),
            )
            .here(text!("'{name}' is only for {}", of.places()))
            .help(text!(
                "add the targets of '{name}' to the '[require]', or take it out"
            ));
            let mut d = self.note_needs(d, t);
            if self.kind(s) == Kind::Subscript {
                // Upstream names the parenthesis behind the word.
                let word = self.sources.first_word(self.syms[s].span);
                d = d.token(Span::at(word.end, 1));
            }
            self.diags.push(d);
        }
        Ok(())
    }
    /// Compares a type with one that it inherits from or conforms to.
    fn check_inheritance(&mut self, base: Sym) -> Res<()> {
        let s = self.syms[base].parent;
        let t = self.type_of(base)?;
        let Some((above, _)) = self.head(t) else {
            return Ok(());
        };
        let (above_need, own) = (self.need_of(above)?, self.need_of(s)?);
        let Err(lack) = self.need(above_need).allows(self.need(own), true) else {
            return Ok(());
        };
        let (name, above_name) = (self.title(s), text!("{}", self.sym_name(above)));
        let span = self.syms[s].span;
        let promise = text!("'{above_name}' is available there, so '{name}' has to be, too");
        let found = match lack {
            Lack::Beyond(c) => {
                let (code, what) = match c.stage() {
                    Some(_) => (36117, "stage"),
                    None => (36108, "target"),
                };
                let c = c.public_name();
                let d = Diag::error(
                    code,
                    span,
                    text!("'{name}' is available for the {what} '{c}', and '{above_name}' is not"),
                );
                List::from([d.help(text!(
                    "take '{c}' out of the '[require]' of '{name}', or add it to that of '{above_name}'"
                ))])
            }
            Lack::Target(c) | Lack::Stage { stage: c, .. } => {
                let c = c.public_name();
                let d = Diag::error(36118, span, text!("'{name}' is not available for '{c}'"));
                List::from([d.here(promise).help(text!(
                    "add '{c}' to the '[require]' of '{name}', or take it out of that of '{above_name}'"
                ))])
            }
            Lack::Features(caps) => {
                let each = caps.iter().map(|c| {
                    let c = c.public_name();
                    let d = Diag::error(
                        36114,
                        span,
                        text!("'{name}' needs '{c}', and '{above_name}' does not"),
                    );
                    d.help(text!(
                        "add '{c}' to the '[require]' of '{above_name}', or take it out of that of '{name}'"
                    ))
                });
                each.collect()
            }
        };
        for d in found {
            let d = self.note_needs(d, above);
            self.diags.push(d);
        }
        Ok(())
    }
    /// Compares a member with the requirement of the interface that it fulfils.
    fn check_fulfilled(&mut self, own: Sym, asked: Sym) -> Res<()> {
        // Modules of the first version did not have to say anything.
        if self.version_of(own) <= 2018 {
            return Ok(());
        }
        if self.declared_need(own)?.is_empty() && self.declared_need(asked)?.is_empty() {
            return Ok(());
        }
        let (wanted, need) = (self.promised_need(asked)?, self.need_of(own)?);
        let Err(lack) = wanted.allows(self.need(need), true) else {
            return Ok(());
        };
        let name = self.title(own);
        let i = text!("{}", self.sym_name(self.syms[asked].parent));
        let span = self.syms[own].span;
        let found = match lack {
            Lack::Beyond(c) => {
                let (code, what) = match c.stage() {
                    Some(_) => (36117, "stage"),
                    None => (36108, "target"),
                };
                let c = c.public_name();
                let text = text!(
                    "'{name}' is available for the {what} '{c}', which '{i}' does not ask for"
                );
                List::from([Diag::error(code, span, text)
                    .help(text!("take '{c}' out of the '[require]' of '{name}', or add it to that of the requirement"))])
            }
            Lack::Target(c) | Lack::Stage { stage: c, .. } => {
                let c = c.public_name();
                let text = text!("'{name}' is not available for '{c}', which '{i}' asks for");
                List::from([Diag::error(36119, span, text)
                    .help(text!("add '{c}' to the '[require]' of '{name}', or take it out of that of the requirement"))])
            }
            Lack::Features(caps) => {
                let each = caps.iter().map(|c| {
                    let c = c.public_name();
                    let text = text!("'{name}' needs '{c}', which '{i}' does not allow");
                    Diag::error(36110, span, text).help(text!(
                        "add '{c}' to the '[require]' of the requirement, or do without it"
                    ))
                });
                each.collect()
            }
        };
        for d in found {
            let d = self.note_needs(d, asked);
            self.diags.push(d);
        }
        Ok(())
    }
}

// Entry points.

/// Says that an entry point does not run on a target. `missing` is the answer of [`Offer::check`].
pub fn shortage(name: &str, stage: Stage, place: Span, offer: &Offer, missing: &[Cap]) -> Diag {
    let (lang, missing) = (offer.platform.lang, offer.named(missing));
    let (target, stage) = (lang.name(), stage.name());
    if missing.is_empty() {
        return Diag::error(
            36107,
            place,
            text!("'{name}' cannot run in the '{stage}' stage for the target '{target}'"),
        );
    }
    let all = listed(&missing, " and ");
    Diag::error(
        41013,
        place,
        text!(
            "'{name}' needs {all}, which is more than the profile and the capabilities of the target '{target}' allow"
        ),
    )
    .help(text!("compile with {}", options_for(&missing, lang)))
}

/// The options that give a target what is missing, as a part of a sentence.
///
/// The versions of other languages stand for features here, and are no profile for this one.
pub fn options_for(missing: &[Cap], lang: Lang) -> Text {
    let mut out = Text::new();
    let is_version = |c: &&Cap| c.is_version_of(lang);
    let version = missing.iter().find(is_version);
    if let Some(v) = version {
        out.push_str(&text!("the profile '{}' or a later one", v.profile_name()));
    }
    let others = missing.iter().filter(|c| !is_version(c));
    let names: List<&str> = others.map(|c| c.public_name()).collect();
    if !names.is_empty() {
        out.push_str(if version.is_some() { ", and " } else { "" });
        let word = if names.len() == 1 {
            "capability"
        } else {
            "capabilities"
        };
        out.push_str(&text!("the {word} '{}'", Text::joined(&names, "+")));
    }
    out
}

impl World {
    /// Compares the stage of an entry point with the one in the name of the profile, which says only what somebody expected.
    pub fn check_profile(&mut self, e: crate::EntryPoint, offer: &Offer, profile: Option<Stage>) {
        let Term::Ref { sym, .. } = self.terms.get(e.func) else {
            return;
        };
        if self.ignores_needs || offer.rule == Rule::Any {
            return;
        }
        if let (Some(expected), Some(marked)) = (profile, self.stage_of(sym))
            && expected != marked
        {
            let attribute = self.ast_of(sym);
            let attribute = attribute.attr(self.syms[sym].decl, self.attrs.shader);
            if let Some(span) = attribute.map(|m| m.span) {
                let d = Diag::warning(
                    36112,
                    self.sources.first_word(span),
                    text!(
                        "'{}' runs in the '{}' stage, but the profile of the target is for '{}'",
                        self.sym_name(sym),
                        marked.name(),
                        expected.name()
                    ),
                );
                self.diags
                    .push(d.help("choose a profile without a stage, such as 'sm_6_0'"));
            }
        }
    }
    /// Compares what an entry point needs with what a target has.
    ///
    /// `is_shader` is not set for a function that only other code of the device calls.
    /// Such a function takes ordinary values, and Metal has it even for stages of which it has no shaders.
    pub fn check_entry_needs(
        &mut self,
        e: crate::EntryPoint,
        offer: &Offer,
        is_shader: bool,
    ) -> Res<()> {
        let Term::Ref { sym, args } = self.terms.get(e.func) else {
            return Ok(());
        };
        if self.ignores_needs || offer.rule == Rule::Any {
            return Ok(());
        }
        let m = self.module_of(sym);
        self.report_mistake(m, |w| w.lack_of_entry(e, sym, args, offer, is_shader))
    }
    fn lack_of_entry(
        &mut self,
        e: crate::EntryPoint,
        sym: Sym,
        args: slag_ir::ListId,
        offer: &Offer,
        is_shader: bool,
    ) -> Res<Option<Diag>> {
        let place = self.syms[sym].span;
        let mut uses = self.uses_of_start(sym, args)?;
        // The device runs the function for a whole patch as a part of the hull shader.
        let mut patch = None;
        if e.stage == Stage::Hull
            && let Some((_, at)) = self.patch_function_name(sym)
            && let Some(func) = self.patch_function(sym)?
            && let Term::Ref { sym: f, args } = self.terms.get(func)
        {
            uses.push(Use::new(What::Decl(f), at));
            uses.extend(self.uses_of_signature(f, args)?);
            patch = Some(f);
        }
        let mut need = Need::default();
        for u in &uses {
            let one = self.need_of_use(u, Place::Decl(sym))?;
            need = need.and(&one);
        }
        let fits = match is_shader {
            false => offer.check_called(e.stage, &need),
            true => offer.check(e.stage, &need),
        };
        let Err(missing) = fits else {
            return Ok(None);
        };
        if missing.is_empty()
            && is_shader
            && let Some(d) = self.no_ray_parameters(e.stage, sym, offer)?
        {
            return Ok(Some(d));
        }
        let name = text!("{}", self.sym_name(sym));
        let mut d = shortage(&name, e.stage, place, offer, &missing);
        for u in &uses {
            let one = self.need_of_use(u, Place::Decl(sym))?;
            if one.is_empty() || !offer.is_lacking(e.stage, &one, &missing) {
                continue;
            }
            d = match u.what {
                What::Decl(s) if s == sym => {
                    self.explain(d, s, &|n| offer.is_lacking(e.stage, n, &missing))?
                }
                What::Decl(s) => {
                    let d = d.note(u.span, text!("'{}' is used here", self.title(s)));
                    match Some(s) == patch {
                        true => self.explain(d, s, &|n| offer.is_lacking(e.stage, n, &missing))?,
                        false => self.note_needs(d, s),
                    }
                }
                What::Word(w, _) => d.note(u.span, text!("'{w}' is used here")),
                _ => d,
            };
        }
        Ok(Some(d))
    }
    /// What a function uses that something outside of the program starts, with all that its parameters bring in.
    fn uses_of_start(&mut self, sym: Sym, args: slag_ir::ListId) -> Res<List<Use>> {
        let place = self.syms[sym].span;
        let mut uses = List::from([Use::new(What::Decl(sym), place)]);
        // Everything that the host chose for it counts, and types with arguments of their own.
        for t in List::from(self.terms.list(args)) {
            uses.extend(uses_of_type(self, t, place));
        }
        uses.extend(self.uses_of_signature(sym, args)?);
        Ok(uses)
    }
    /// Says that a function which only other code of the device calls cannot run in any stage of a target.
    pub fn report_no_stage(&mut self, func: TermId, offer: &Offer) -> Res<()> {
        let Term::Ref { sym, args } = self.terms.get(func) else {
            return Ok(());
        };
        let place = self.syms[sym].span;
        let mut needs = List::new();
        for u in &self.uses_of_start(sym, args)? {
            needs.push((u.clone(), self.need_of_use(u, Place::Decl(sym))?));
        }
        let name = text!("{}", self.sym_name(sym));
        let is_lacking = |s: Stage, n: &Need| offer.check_called(s, n).is_err();
        let is_lost = |n: &Need| Stage::ALL.iter().all(|&s| is_lacking(s, n));
        let target = offer.platform.lang.name();
        let what = text!("'{name}' cannot run in any stage for the target '{target}'");
        let d = Diag::error(36107, place, what);
        // Where each thing has a stage of its own, those that compute shaders lack say why there is none for all.
        let d = match needs.iter().any(|(_, n)| is_lost(n)) {
            true => self.explain_uses(d, sym, &needs, &is_lost)?,
            false => self.explain_uses(d, sym, &needs, &|n| is_lacking(Stage::Compute, n))?,
        };
        self.diags.push(d);
        Ok(())
    }
    /// Points at the uses of a function that bring in a need.
    fn explain_uses(
        &mut self,
        mut d: Diag,
        sym: Sym,
        needs: &[(Use, Need)],
        has_it: &dyn Fn(&Need) -> bool,
    ) -> Res<Diag> {
        for (u, _) in needs.iter().filter(|(_, n)| has_it(n)) {
            d = match u.what {
                What::Decl(s) if s == sym => self.explain(d, s, has_it)?,
                What::Decl(s) => {
                    let d = d.note(u.span, text!("'{}' is used here", self.title(s)));
                    self.note_needs(d, s)
                }
                What::Word(w, _) => d.note(u.span, text!("'{w}' is used here")),
                _ => d,
            };
        }
        Ok(d)
    }
    /// Reports what a shader exchanges with others that run for a ray, for a target that has nothing like it.
    fn no_ray_parameters(&mut self, stage: Stage, s: Sym, offer: &Offer) -> Res<Option<Diag>> {
        let exchanges = matches!(
            stage,
            Stage::AnyHit | Stage::ClosestHit | Stage::Miss | Stage::Callable
        );
        let target = offer.has.only_target().map_or("target", Cap::public_name);
        if !exchanges || target != "metal" {
            return Ok(None);
        }
        let sig = self.sig(s)?;
        let sig = &self.sig_table[sig];
        let mut places: List<Span> = sig.params.iter().map(|p| p.span).collect();
        if sig.result != TermId::VOID {
            places.push(self.syms[s].span);
        }
        let mut places = places.into_iter();
        let Some(first) = places.next() else {
            return Ok(None);
        };
        let stage = stage.name();
        let what = text!("the target '{target}' has no parameters for the '{stage}' stage");
        let mut d = Diag::error(39032, first, what).help(
            "compile this entry point for SPIR-V or Direct3D, or look for hits with a 'RayQuery'",
        );
        for at in places {
            d = d.label(at, text!("this cannot be passed on '{target}' either"));
        }
        Ok(Some(d))
    }
    /// What the values of the hardware need that a declaration names, for those that need more than the stage.
    fn system_uses(&mut self, ast: &Ast, d: Option<DeclId>, out: &mut List<Use>) {
        let Some(d) = d else { return };
        for m in ast.mods(d).iter().filter(|m| m.kind == ModKind::Semantic) {
            for cap in self.needs_of_semantic(m.name) {
                let word = System::from_semantic(self.name(m.name)).map_or("", System::name);
                out.push(Use::new(What::Word(word, cap), m.span));
            }
        }
    }
    /// The types that the parameters and the result of an entry point are made of, and the system values that not every device has.
    ///
    /// The target has to lay them out, so the types of fields count too, although no code may ever touch them.
    fn uses_of_signature(&mut self, f: Sym, args: slag_ir::ListId) -> Res<List<Use>> {
        // A type can point to itself with other arguments without an end.
        const MOST: usize = 1000;
        let sig = self.sig(f)?;
        let sig = self.fill_sig(sig, args)?;
        let decl = self.decl(f);
        let mut all = List::new();
        for p in sig.params.iter() {
            let ty = p.decl.and_then(|d| self.ast_of(f).decls[d].ty);
            all.push((p.ty, ty, p.span, p.decl));
        }
        all.push((sig.result, decl.ty, self.syms[f].span, None));
        let mut out = List::new();
        for (t, written, span, d) in all {
            let ast = self.ast_of(f);
            let span = written.map_or(span, |e| ast.expr_tokens[named_part(&ast, e)]);
            self.system_uses(&ast, d, &mut out);
            let mut seen = Set::new();
            let mut open = List::from([t]);
            while let Some(t) = open.pop().filter(|_| seen.len() < MOST) {
                if !seen.insert(t) {
                    continue;
                }
                let term = self.terms.get(t);
                open.extend(self.terms.parts(term));
                let Term::Ref { sym, args } = term else {
                    continue;
                };
                if self.kind(sym) != Kind::Struct || self.is_endless(t)? {
                    continue;
                }
                out.push(Use::new(What::Decl(sym), span));
                for field in self.fields_of(sym)? {
                    let d = self.syms[field].decl;
                    self.system_uses(&self.ast_of(field), Some(d), &mut out);
                    let ty = self.type_of(field)?;
                    open.push(self.fill(ty, args)?);
                }
            }
        }
        Ok(out)
    }
}

// Messages.

impl World {
    /// How messages call a declaration.
    pub fn title(&self, s: Sym) -> Text {
        let d = &self.syms[s];
        match d.kind {
            Kind::Ctor => text!("{}.__init", self.title(d.parent)),
            Kind::Subscript => text!("{}.__subscript", self.title(d.parent)),
            Kind::Get | Kind::Set | Kind::RefGet => self.title(d.parent),
            // These stand for what a type inherits from, and for the type that is extended.
            Kind::Base | Kind::Extension => match self.types.get(&s) {
                Some(&Fact::Done(t)) => match self.head_read(t) {
                    Some((above, _)) => self.title(above),
                    None => Text::from(self.sym_name(d.parent)),
                },
                _ => Text::from(self.sym_name(d.parent)),
            },
            _ => Text::from(self.sym_name(s)),
        }
    }
    /// Points at a declaration and at what it says about its needs.
    pub fn note_needs(&mut self, d: Diag, s: Sym) -> Diag {
        let name = self.title(s);
        let (says, first) = self.requires_as_written(s);
        let class = match self.kind(s) {
            Kind::Class => Some(s),
            _ => self.owner(s).filter(|&o| self.kind(o) == Kind::Class),
        };
        let class = class.map(|c| (self.syms[c].span, text!("{}", self.sym_name(c))));
        // What comes with slag has no place that a user could change.
        if self.comes_with_compiler(s) {
            let from = match self.has(s, flag::LIBRARY) {
                true => Text::from("the core library"),
                false => {
                    let module = self.modules[self.module_of(s)].name;
                    text!("the module '{}'", self.name(module))
                }
            };
            let what = match class {
                Some((_, class)) => {
                    text!(
                        "'{name}' of {from} needs the memory of a CPU, because '{class}' is a class"
                    )
                }
                None => text!("'{name}' of {from} has {says}"),
            };
            return d.note(Span::NONE, what);
        }
        let d = d.note(self.syms[s].span, text!("'{name}' is declared here"));
        let d = match class {
            Some((at, class)) => d.note(
                at,
                text!("'{class}' is a class, whose objects need the memory of a CPU; a struct works on other targets"),
            ),
            None => d,
        };
        match first {
            Some(at) => d.note(at, text!("this says what '{name}' needs")),
            None => d,
        }
    }
    /// The nearest `[require(...)]`s around a declaration, with short names instead of what they stand for, and the place of the first.
    fn requires_as_written(&self, s: Sym) -> (Text, Option<Span>) {
        let mut out = Text::new();
        let mut first = None;
        let mut at = s;
        while !at.is_none() && out.is_empty() {
            let d = &self.syms[at];
            if d.flags & flag::MADE == 0 && d.kind != Kind::Module {
                let ast = &self.units[d.unit].ast;
                let all = ast.mods(d.decl).iter();
                for m in all.filter(|m| m.kind == ModKind::Attribute) {
                    if m.name != self.attrs.require {
                        continue;
                    }
                    let names = ast.args(m.args).iter().filter_map(|&e| match ast.exprs[e] {
                        Expr::Name(n) => Some(self.name(n)),
                        _ => None,
                    });
                    first = first.or_else(|| Some(self.sources.first_word(m.span)));
                    out.push_str(if out.is_empty() { "'" } else { " " });
                    out.push_str(&text!("[require({})]", Text::joined(names, ", ")));
                }
            }
            at = d.parent;
        }
        out.push_str(if out.is_empty() { "" } else { "'" });
        (out, first)
    }
    /// The word that stands for a use in the body of a function, such as the name of what it calls.
    fn word_of_use(&mut self, f: Sym, u: &Use) -> Res<Span> {
        let span = u.span;
        let is_ctor = matches!(u.what, What::Decl(s) if self.kind(s) == Kind::Ctor);
        let messages = self.diags.len();
        let around = match self.made.get(&f) {
            Some(_) => None,
            None => self.decl(f).body,
        };
        let mut found = None;
        // The tree of the body is not kept, because only mistakes need it again.
        if let Some(range) = around {
            let (tokens, options) = {
                let u = &self.units[self.syms[f].unit];
                (u.tokens.clone(), u.options)
            };
            let (ast, _) = self.parse_within(f, &[], |around, cx| {
                slag_syntax::parse_body(&tokens, range, options, around, cx)
            })?;
            self.diags.truncate(messages);
            let mut all = ast.expr_spans.ids().rev();
            found = match all.find(|&e| ast.expr_spans[e] == span) {
                Some(e) => Some(ast.expr_tokens[named_part(&ast, e)]),
                // A variable stands for its type, except where it calls a constructor.
                None if is_ctor => None,
                None => {
                    let mut all = ast.decls.iter();
                    let of = all.find(|(_, d)| d.name_span == span);
                    let ty = of.and_then(|(_, d)| d.ty);
                    ty.map(|t| ast.expr_tokens[named_part(&ast, t)])
                }
            };
        }
        Ok(found.unwrap_or_else(|| self.sources.first_word(span)))
    }
    fn report_conflict(&mut self, u: &Use, need: &Need, sum: &Need, place: Place) -> Res<()> {
        let f = place.function();
        let word = self.word_of_use(f, u)?;
        let name = self.title(f);
        let (need, sum) = (need.places(), sum.places());
        let named = match u.what {
            // What stands around a lambda limits it. No program knows a name for its struct.
            What::Decl(s) if self.is_lambda(f) && self.owner(f) == Some(s) => {
                Some(self.syms[s].parent)
            }
            What::Decl(s) | What::Asked(s) => Some(s),
            _ => None,
        };
        let what = match &u.what {
            What::Default(..) => Text::from("the value for what is left out here"),
            What::Start(s) => text!("the first value of '{}'", self.title(*s)),
            What::Word(w, _) => text!("'{w}'"),
            What::Choice(c) => text!("this '{}'", c.name()),
            What::Decl(s) | What::Asked(s) => text!("'{}'", self.title(named.unwrap_or(*s))),
        };
        let code = match (place, &u.what) {
            (Place::Case(_), _) => 36102,
            (_, What::Decl(_) | What::Asked(_)) => 36100,
            _ => 36101,
        };
        let whole = match place {
            Place::Decl(f) if self.is_lambda(f) => Text::from("the lambda"),
            Place::Decl(_) => text!("'{name}'"),
            Place::Case(_) => Text::from("this case"),
        };
        let mut d = Diag::error(
            code,
            word,
            text!("{what} is only for {need}, which the rest of {whole} excludes"),
        )
        .here(text!("the rest is only for {sum}"));
        if let Some(s) = named {
            d = self.note_needs(d, s);
        }
        self.diags
            .push(d.help("move code for different targets into the cases of a '__target_switch'"));
        Ok(())
    }
    fn report_unreachable_case(&mut self, span: Span, cap: Cap, f: Sym, require: &Need) {
        let cap = cap.public_name();
        let name = self.title(f);
        let d = Diag::error(
            36101,
            span,
            text!("the '[require]' of '{name}' excludes the case '{cap}'"),
        )
        .here(match require.is_impossible() {
            true => Text::from("no target has everything in that '[require]'"),
            false => text!("'{name}' is only for {}", require.places()),
        })
        .help(text!(
            "remove the case, or add '[require({cap})]' to '{name}'"
        ));
        let d = self.note_needs(d, f);
        self.diags.push(d);
    }
    fn report_wrong_case(&mut self, f: Sym, body: Loc, label: Span, case: &Need, need: &Need) {
        let word = self.sources.word_at(body);
        let (case, need) = (case.places(), need.places());
        let d = Diag::error(
            36101,
            word,
            text!("the code of this case is only for {need}, which the case excludes"),
        )
        .label(label, text!("this is for {case}"))
        .help("move the code into a case for a target that has what it needs");
        let d = self.note_needs(d, f);
        self.diags.push(d);
    }
    fn report_case_conflict(&mut self, span: Span, cap: Option<Cap>, new: &Need, old: &Need) {
        let name = match cap {
            Some(c) => text!("case '{}'", c.public_name()),
            None => Text::from("'default'"),
        };
        let more = listed(&old.missing(new), " and ");
        let less = listed(&new.missing(old), " and ");
        let d = Diag::error(
            36120,
            span,
            text!("the {name} needs {more} but not {less}, which an earlier case for the same target needs"),
        )
        .help("write the cases for one target so that each needs everything that the one before needs");
        self.diags.push(d);
    }
    /// Says that a function uses more than its `[require]` allows, and what brings it in.
    fn report_lack(&mut self, s: Sym, lack: &Lack) -> Res<()> {
        let name = self.title(s);
        let span = self.syms[s].span;
        match lack {
            Lack::Target(t) => {
                let need = t.need();
                let t = t.public_name();
                let d = Diag::error(
                    36108,
                    span,
                    text!(
                        "'{name}' is declared for the target '{t}', but uses something that is not available there"
                    ),
                );
                let d = self.explain(d, s, &|n| n.excludes(&need))?;
                self.diags.push(d.help(text!(
                    "take '{t}' out of the '[require]' of '{name}', or use a '__target_switch' with a case for '{t}'"
                )));
            }
            Lack::Stage { stage, target } => {
                let need = target.need().and(&stage.need());
                let (stage, target) = (stage.public_name(), target.public_name());
                let d = Diag::error(
                    36117,
                    span,
                    text!(
                        "'{name}' is declared for the stage '{stage}' on '{target}', but uses something that is not available there"
                    ),
                );
                let d = self.explain(d, s, &|n| n.excludes(&need))?;
                self.diags.push(d.help(text!(
                    "name in the '[require]' of '{name}' only stages that have it, or use a '__stage_switch' with a case for '{stage}'"
                )));
            }
            Lack::Beyond(c) => {
                self.explain_feature(s, *c)?;
            }
            Lack::Features(caps) => {
                for &c in caps.iter() {
                    self.explain_feature(s, c)?;
                }
            }
        }
        Ok(())
    }
    /// Reports that a function uses another one whose `[require]` excludes what its body needs.
    ///
    /// Only its module sees the other one, so nobody has compared the two. A conflict inside of a body has been reported there.
    fn report_torn(&mut self, s: Sym) -> Res<()> {
        let messages = self.diags.len();
        let mut seen: Set<Sym> = [s].into_iter().collect();
        let mut path: List<(Sym, Use)> = List::new();
        let mut at = s;
        while at == s || !self.is_torn(at)? {
            let next = self.first_use(at, &seen, &Need::is_impossible)?;
            at = match next {
                Some(u) if let What::Decl(next) = u.what => {
                    seen.insert(next);
                    path.push((at, u));
                    next
                }
                _ => match path.pop() {
                    Some((caller, _)) => caller,
                    None => return Ok(()),
                },
            };
        }
        self.diags.truncate(messages);
        let declared = self.declared_need(at)?;
        let (name, other) = (self.title(s), self.title(at));
        let d = Diag::error(
            36104,
            self.syms[s].span,
            text!("'{name}' uses '{other}', whose '[require]' excludes what its body needs"),
        );
        let d = self.note_way(d, &path)?;
        let d = self.explain(d, at, &|n| n.excludes(&declared))?;
        self.diags.push(d.help(text!(
            "name in the '[require]' of '{other}' only targets on which its body can run"
        )));
        Ok(())
    }
    /// Whether what stands before a function excludes what its body needs, although each of the two is possible.
    fn is_torn(&mut self, s: Sym) -> Res<bool> {
        if !self.has_body(s) || self.access_of(s) == Access::Public {
            return Ok(false);
        }
        let messages = self.diags.len();
        let (declared, used) = (self.declared_need(s)?, self.used_need(s)?);
        self.diags.truncate(messages);
        let is_possible = !declared.is_impossible() && !used.is_impossible();
        Ok(is_possible && declared.and(&used).is_impossible())
    }
    fn explain_feature(&mut self, s: Sym, c: Cap) -> Res<()> {
        let name = self.title(s);
        let d = Diag::error(
            36104,
            self.syms[s].span,
            text!(
                "'{name}' needs '{}', which its '[require]' does not name",
                c.public_name()
            ),
        );
        let d = self.explain(d, s, &|n| n.mentions(c))?;
        self.diags.push(d.help(text!(
            "add '{}' to the '[require]' of '{name}'",
            c.public_name()
        )));
        Ok(())
    }
    /// Follows a need from use to use until the declaration that brings it in.
    pub(crate) fn explain(
        &mut self,
        d: Diag,
        from: Sym,
        has_it: &dyn Fn(&Need) -> bool,
    ) -> Res<Diag> {
        let path = self.way_to(from, has_it)?;
        self.note_way(d, &path)
    }
    /// Points at uses that lead from one to the next, and at what the last one says about its needs.
    fn note_way(&mut self, mut d: Diag, path: &[(Sym, Use)]) -> Res<Diag> {
        // Everything that it looks at has been reported before.
        let messages = self.diags.len();
        let last = path.len().saturating_sub(1);
        for (i, (by, u)) in path.iter().enumerate() {
            // The middle of a long way helps nobody.
            if (8..last).contains(&i) {
                continue;
            }
            let word = self.word_of_use(*by, u)?;
            let text = match &u.what {
                What::Decl(s) if self.is_lambda(*s) => Text::from("a lambda is called here"),
                What::Decl(s) | What::Asked(s) => text!("'{}' is used here", self.title(*s)),
                What::Default(..) => Text::from("the value for what is left out here needs it"),
                // The next step stands in the value itself.
                What::Start(_) => continue,
                What::Word(w, cap) => text!("'{w}' is only for {}", cap.need().places()),
                What::Choice(c) => {
                    let need = self.need_of_choice(c, Place::Decl(*by))?;
                    text!("this '{}' is only for {}", c.name(), need.places())
                }
            };
            d = d.note(word, text);
            if let (What::Decl(s) | What::Asked(s), true) = (&u.what, i == last) {
                d = self.note_needs(d, *s);
            }
        }
        self.diags.truncate(messages);
        Ok(d)
    }
    /// The uses that lead from a function to the declaration that brings in a need, each with the declaration that has it.
    fn way_to(&mut self, from: Sym, has_it: &dyn Fn(&Need) -> bool) -> Res<List<(Sym, Use)>> {
        let messages = self.diags.len();
        let mut seen: Set<Sym> = [from].into_iter().collect();
        let mut path: List<(Sym, Use)> = List::new();
        let mut at = from;
        loop {
            let Some(u) = self.first_use(at, &seen, has_it)? else {
                // Functions that call each other can lead away from the cause.
                match path.pop() {
                    Some((caller, _)) => at = caller,
                    None => break,
                }
                continue;
            };
            let next = match &u.what {
                What::Decl(s) => Some(*s),
                What::Default(s, i) => Some(self.default_function(*s, *i)?),
                What::Start(part) => self.start_function(*part)?,
                What::Asked(_) | What::Word(..) | What::Choice(_) => None,
            };
            path.push((at, u));
            let Some(s) = next else { break };
            seen.insert(s);
            at = s;
            let is_said = !self.own_requires(s).is_empty() || has_it(&self.declared_need(s)?);
            if !self.has_body(s) || is_said {
                break;
            }
        }
        self.diags.truncate(messages);
        Ok(path)
    }
    /// The first thing that a function uses, in its parameters or its body, for which the question is answered with yes.
    fn first_use(
        &mut self,
        s: Sym,
        seen: &Set<Sym>,
        has_it: &dyn Fn(&Need) -> bool,
    ) -> Res<Option<Use>> {
        if !self.has_body(s) {
            return Ok(None);
        }
        let mut uses = List::from(&self.body_uses(s)?[..]);
        uses.extend(self.uses_around(s)?);
        for u in uses {
            if matches!(&u.what, What::Decl(s) if seen.contains(s)) {
                continue;
            }
            let need = self.need_of_use(&u, Place::Decl(s))?;
            if !need.is_empty() && has_it(&need) {
                return Ok(Some(u));
            }
        }
        Ok(None)
    }
}

impl Cases {
    fn name(&self) -> &'static str {
        match self.by_stage {
            true => "__stage_switch",
            false => "__target_switch",
        }
    }
}
