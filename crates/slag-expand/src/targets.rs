//! What a function does on the target when its declaration has code for single targets, and the copying of such code.

use crate::Expansion;
use crate::func::{Copying, Replace};
use slag_base::{Code, Diag, List, Name, Set, Severity, Shared, Span, Text, text};
use slag_ir::spirv::Location;
use slag_ir::*;
use slag_lower::GenericFunc;
use slag_sema::{Instruction, Kind, Meaning, Res, World};

/// Code of one target is in a program for another.
const OTHER_TARGET: Code = Code::own(508);

/// Reports a function that says something about targets, but nothing about this one.
pub(crate) fn report_other_target(w: &mut World, s: Sym, at: Span) -> Res<()> {
    let (name, targets) = (text!("{}", w.name_in_program(s)), w.targets_with_code(s)?);
    let what = match targets.is_empty() {
        true => text!("'{name}' has no code for any target"),
        false => text!("'{name}' has code only for {targets}"),
    };
    let d = Diag::new(Severity::Error, OTHER_TARGET, at, what);
    w.diags
        .push(d.help("give the function a body, which all other targets take"));
    Ok(())
}

/// Warns about a function whose bodies are all for other targets.
pub(crate) fn report_foreign_body(w: &mut World, by: Sym, at: Span) -> Res<()> {
    let (name, targets) = (text!("{}", w.name_in_program(by)), w.targets_with_code(by)?);
    let what = text!("'{name}' has bodies only for {targets}, so the first one is taken");
    let d = Diag::new(Severity::Warning, OTHER_TARGET, at, what);
    let first = "this one is taken";
    let d = d.note(w.syms[by].span, first);
    w.diags.push(d.help(
        "give the function a body without '__specialized_for_target', which all other targets take",
    ));
    Ok(())
}

impl Expansion {
    /// The generic form of what a function does on the target. An error means that the function has no code for it, which has been reported.
    pub(crate) fn body_for_target(
        &mut self,
        w: &mut World,
        s: Sym,
        args: ListId,
    ) -> Res<Result<Option<Shared<GenericFunc>>, ()>> {
        let has = &self.program.target.has;
        let Some(meaning) = w.meaning_for(s, args, has)? else {
            return Ok(Ok(self.bodies.get(w, s)?));
        };
        self.uses_target = true;
        enum Written {
            Text(Name),
            Instruction(Instruction),
        }
        let (by, code) = match meaning {
            Meaning::Body(by) => return Ok(Ok(self.bodies.get(w, by)?)),
            Meaning::Foreign(by) => {
                report_foreign_body(w, by, self.at)?;
                return Ok(Ok(self.bodies.get(w, by)?));
            }
            Meaning::Text(by, code) => (by, Written::Text(code)),
            Meaning::Instruction(by, i) => (by, Written::Instruction(i)),
            Meaning::Nothing => {
                report_other_target(w, s, self.at)?;
                return Ok(Err(()));
            }
        };
        let is_spirv = has.only_target() == Cap::find("spirv");
        if w.decl(s).body.is_some() && self.meets_static(w, s)? {
            let what = text!(
                "'{}' is code of the target here, so nobody passes it the static variable with a resource that its body uses",
                w.name_in_program(s)
            );
            let help = "make the resource a parameter, and write '$0' for it in the code";
            w.diags
                .push(Diag::error(56015, w.syms[s].span, what).help(help));
            return Ok(Err(()));
        }
        let Some(mut to) = slag_lower::written(w, s, by)? else {
            let what = "code of a target for a function that throws, gives a place, or takes functions or any number of arguments";
            self.unsupported(
                w,
                what,
                "write the code in a function without these, and call that",
            );
            return Ok(Err(()));
        };
        if let Written::Text(code) = code
            && !is_spirv
        {
            let v = slag_lower::add_text(w, s, code, &mut to)?;
            return Ok(Ok(Some(Shared::new(to.finish(v, w, s)))));
        }
        // Which instruction is meant can depend on the types.
        for p in to.params.iter_mut() {
            p.ty = w.fill(p.ty, args)?;
        }
        let result = w.fill(to.result, args)?;
        let found = match code {
            Written::Text(code) => {
                let (text, at) = (Text::from(w.name(code)), w.syms[s].span);
                crate::snippet::read(w, &text, &to.params, result, at).map(|f| (f.block, f.more))
            }
            Written::Instruction(i) => crate::instruction::block(w, s, i, &to.params, result),
        };
        let Some((block, more)) = found else {
            return Ok(Err(()));
        };
        let data = w.names.add(&block.write()).0;
        let mut vals: List<Val> = (0..to.params.len()).map(|k| to.b.param(k)).collect();
        vals.extend(more);
        let v = match result {
            TermId::VOID => {
                to.b.emit(Op::Asm, data, &vals, &[]);
                None
            }
            _ => Some(to.b.val(Op::Asm, data, &vals, result)),
        };
        Ok(Ok(Some(Shared::new(to.finish(v, w, s)))))
    }
    /// Whether a body uses a `static` variable that holds a resource, itself or through what it calls.
    fn meets_static(&mut self, w: &mut World, s: Sym) -> Res<bool> {
        let mut seen = Set::from_iter([s]);
        let mut open = List::from([s]);
        while let Some(s) = open.pop() {
            let Some(f) = self.bodies.get(w, s)? else {
                continue;
            };
            w.meter.work(f.body.insts.len());
            for (id, i) in f.body.insts.iter() {
                if i.op.names_function()
                    && let Term::Ref { sym, .. } = w.terms.get(TermId(i.data))
                    && seen.insert(sym)
                {
                    open.push(sym);
                }
                for c in f.body.args(id).iter().filter_map(|a| a.as_const()) {
                    let Term::Ref { sym, .. } = w.terms.get(c) else {
                        continue;
                    };
                    if w.kind(sym) == Kind::Global && w.is_variable(sym) {
                        let ty = w.type_of(sym)?;
                        if w.holds_resources(ty)? {
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    }
}

impl Expansion {
    /// The address of the variable with a location. It takes the place of the number, because nothing else may use the variable, and then it would be left out.
    fn variable_at(&mut self, what: Location, at: Val) -> Option<Val> {
        let number = match *self.module.consts.get(at.as_const()?) {
            Const::Scalar(_, n) => n,
            Const::Zero(_) => 0,
            _ => return None,
        };
        let place = |g: &Global| g.io.and_then(|io| io.location).map(u64::from);
        let is_it = |g: &Global| what.spaces().contains(&g.space) && place(g) == Some(number);
        let found = |(id, g): (GlobalId, &Global)| is_it(g).then_some(id);
        let g = self.module.globals.iter().find_map(found)?;
        Some(self.module.global_addr(g))
    }
}

/// What code of a target does with one of its operands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    Value,
    /// It asks for a type.
    Type,
    /// It never names the operand.
    Nothing,
    /// The number says where the variable is that the code wants.
    Location(Location),
}

impl Replace<'_> {
    /// Copies code of a target. A type among its operands becomes the undefined value of that type, so that whoever changes types later changes it too.
    /// The same happens to a number that the code does not need.
    pub(crate) fn copy_code(
        &mut self,
        c: &mut Copying<'_>,
        id: InstId,
        data: u32,
        use_of: impl Fn(u32) -> Use,
    ) {
        let i = c.src.insts[id];
        let mut args = List::new();
        for (n, &a) in c.src.args(id).iter().enumerate() {
            let use_of = use_of(n as u32);
            let named = a.as_const().filter(|_| use_of == Use::Type);
            let of = match named {
                None if use_of == Use::Nothing => Some(self.term_of(c, a)),
                named => named,
            };
            let of = of.map(|t| Edit::<Generic, Mono>::ty(self, t));
            let is_number = |t: TypeId| {
                let t = self.x.module.types.get(t);
                matches!(t, Type::Scalar(_) | Type::Vector(..) | Type::Matrix { .. })
            };
            args.push(match of.filter(|&t| named.is_some() || is_number(t)) {
                Some(t) => Val::constant(self.x.module.consts.add(Const::Undef(t))),
                None => match (use_of, c.val(a, self)) {
                    (Use::Location(what), at) => self.x.variable_at(what, at).unwrap_or(at),
                    (_, v) => v,
                },
            });
        }
        let results: List<TypeId> = i
            .results
            .iter()
            .map(|r| Edit::<Generic, Mono>::ty(self, c.src.values[r]))
            .collect();
        let new = c.out.emit(i.op, data, &args, &results);
        for (old, new) in i.results.iter().zip(c.out.results(new).iter()) {
            c.map(old, Val::value(new));
        }
    }
    /// Copies the text of `__intrinsic_asm` or of a declaration.
    pub(crate) fn native(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let data = Text::from(self.w.name(Name(i.data)));
        let Some(mut code) = Native::read(&data) else {
            return;
        };
        let count = code.count() as usize;
        let params: Text = c.src.args(id)[..count]
            .iter()
            .map(|&a| if self.is_atomic(c, a) { 'a' } else { 'v' })
            .collect();
        code.params = &params;
        let data = self.w.names.add(&code.write()).0;
        // Nobody needs a value that the text never names. Its type may still matter, and the text has numbers for the others.
        self.copy_code(c, id, data, |n| match n {
            n if code.is_type(n) => Use::Type,
            n if code.uses(n) == 0 => Use::Nothing,
            _ => Use::Value,
        });
    }
    /// Whether a place holds an `Atomic<T>`. After this nobody can tell it from a `T`, but some targets declare it otherwise.
    fn is_atomic(&mut self, c: &Copying<'_>, v: Val) -> bool {
        let mut t = self.term_of(c, v);
        while let Term::Mode { ty, .. } = self.w.terms.get(t) {
            t = ty;
        }
        matches!(self.w.terms.get(t), Term::Ref { sym, .. } if self.magic(sym) == "atomic")
    }
}
