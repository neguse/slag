//! Statements.

use super::expr::{Expr, Prec};
use super::globals::Hidden;
use super::memory::{Abi, Stored};
use super::plan::{Logic, Plan};
use super::{Emitter, entry::Output, own, references};
use slag_base::{Diag, List, Map, Set, Span, Text, text};
use slag_ir::*;

/// An expression longer than this gets a name even where it could stand in place.
const LONG: usize = 240;

/// A step with more instructions than this, or with regions, is written once even if several jumps lead to it.
const SHORT_STEP: usize = 16;

/// The function that is being written.
#[derive(Default)]
pub struct Frame {
    pub func: Option<FuncId>,
    pub plan: Plan,
    pub values: Map<ValueId, Expr>,
    /// The fields of parameters that are not in one struct.
    pub pieces: Map<(ValueId, u32), Expr>,
    /// Values whose text consists of constants only.
    pub constant: Set<ValueId>,
    /// Places that this function reaches in another way than the rest of the file.
    pub hidden: Map<Hidden, Expr>,
    /// The regions around the current statement that jumps can name.
    pub targets: Map<InstId, Exit>,
    /// The variables of outer constructs that these results go to, and nowhere else.
    pub passed: Map<ValueId, Text>,
    /// What `return` has to do with the result.
    pub output: Output,
    /// What the entry point says about itself, for functions that something outside starts.
    pub setup: Setup,
    /// Whether this is the function of a hull shader that runs once for a patch.
    pub folds: bool,
    /// The object of Metal that receives a mesh, or how many meshes there should be.
    pub mesh: Text,
    /// What the object of Metal wants for each vertex of a mesh.
    pub vertex: Output,
}

/// How jumps to an instruction are written.
#[derive(Clone, Default)]
pub struct Exit {
    results: List<Text>,
    /// The variables of the parameters of the first region.
    params: List<Text>,
    /// The variables of the parameters of the second region, when it is written at the start of the loop.
    step: Option<List<Text>>,
    /// Whether the step being written is at the end of the loop, where no jump is needed.
    last: bool,
}

impl<'a> Emitter<'a> {
    pub fn body(&self) -> &'a Body<Target> {
        let f = self.frame.func.expect("only functions have statements");
        &self.m.funcs[f].body
    }

    /// Writes the instructions of a region.
    pub fn region(&mut self, r: RegionId) {
        if !self.enter("statements inside statements") {
            return;
        }
        let body = self.body();
        self.find_passed(r);
        for &i in body.insts_of(r) {
            if self.is_full() {
                break;
            }
            self.inst(i);
        }
        self.leave();
    }

    fn inst(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        if !inst.loc.is_unknown() {
            self.span = Span::at(inst.loc, 1);
        }
        self.place = Some(inst.loc);
        match inst.op {
            Op::Block => {
                self.declare_results(i);
                self.region(inst.regions.at(0));
            }
            Op::If => match self.frame.plan.logic.get(&i).copied() {
                Some(l) => self.operator_if(i, l),
                None => self.if_(i),
            },
            Op::Switch => self.switch(i),
            Op::Loop => self.loop_(i),
            Op::Break => {
                let target = InstId(inst.data);
                if !self.branch(i) {
                    let results = self.results_of(target);
                    self.assign(&results, body.args(i));
                }
                let left = &body.insts[target];
                // In WGSL a case ends at its last statement, and nothing falls into the next one.
                let ends_case = self.lang == Lang::Wgsl
                    && left.op == Op::Switch
                    && left.regions.iter().any(|r| body.terminator(r) == Some(i));
                if matches!(left.op, Op::Loop | Op::Switch) && !ends_case {
                    self.put("break;");
                }
            }
            Op::Continue => self.continue_(i),
            Op::Next => {
                let target = InstId(inst.data);
                let exit = self.exit(target);
                self.assign(&exit.params, body.args(i));
                if exit.step.is_none() && !exit.last {
                    self.put("continue;");
                }
            }
            Op::Return => {
                let last = body.terminator(body.root) == Some(i);
                if !(last && body.args(i).is_empty()) {
                    self.return_(body.args(i).first().copied());
                }
            }
            Op::Unreachable => self.unreachable(i),
            Op::Discard => {
                if !self.only_fragments() {
                    self.lacks_operation("discard");
                }
                self.put(match self.lang {
                    Lang::Metal => "discard_fragment();",
                    // The pixel has to go on, or it could not see that it is a helper from here on.
                    Lang::Glsl if self.m.uses(Op::IsHelper) => "demote;",
                    _ => "discard;",
                });
            }
            Op::Interlock | Op::DebugBreak | Op::Abort => self.stage_statement(i),
            Op::EmitVertex | Op::EndStrip | Op::OutletSet | Op::MeshCounts | Op::DispatchMesh => {
                self.primitive_statement(i)
            }
            Op::Native | Op::NativeRead => self.native(i),
            Op::Asm => self.declared_instruction(i),
            Op::Header => self.header(i),
            Op::Var => self.var(i),
            Op::Store => {
                let [place, value] = [body.args(i)[0], body.args(i)[1]];
                match self.frame.plan.init.get(&i) {
                    Some(&var) => self.declare_var(var, Some(value)),
                    None => {
                        let mut to = self.place(place);
                        if let Some(c) = to.component.take()
                            && !c.is_packed
                            && let Some(v) = self.in_parts(&c.vector, c.of)
                        {
                            to = v.index(&c.index.0).stored(to.stored);
                        }
                        let v = self.val(value);
                        self.store(&to, &v, value);
                    }
                }
            }
            Op::StoreSwizzle => {
                let place = self.place(body.args(i)[0]);
                let v = self.val(body.args(i)[1]);
                let ty = self.val_type(body, body.args(i)[0]);
                let s = Swizzle(inst.data);
                match self.in_parts(&place.primary(), ty) {
                    Some(parts) if !place.stored.packed => self.store_swizzle(&parts, s, &v),
                    _ => self.store_swizzle(&place, s, &v),
                }
            }
            Op::WithField | Op::WithElem | Op::WithSwizzle => self.with(i),
            Op::Call => self.call(i),
            Op::Select if self.needs_statement(body, i) => {
                let [c, a, b] = [body.args(i)[0], body.args(i)[1], body.args(i)[2]];
                let name = self.declare_result(i);
                let c = self.val(c);
                self.put(text!("if({})", c.text));
                self.open();
                self.assign(core::slice::from_ref(&name), &[a]);
                self.close();
                self.put("else");
                self.open();
                self.assign(&[name], &[b]);
                self.close();
            }
            op => {
                if op.is_removable() && self.is_unused(i) {
                    return;
                }
                if self.resource_statement(i) {
                    return;
                }
                if op == Op::Field
                    && let Some(v) = body.args(i)[0].as_value()
                    && let Some(e) = self.frame.pieces.get(&(v, inst.data)).cloned()
                {
                    self.bind(i, e);
                    return;
                }
                let mut args = List::new();
                for (k, &a) in body.args(i).iter().enumerate() {
                    args.push(match k == 0 && follows_address(op) {
                        true => self.place(a),
                        false => self.val(a),
                    });
                }
                if matches!(self.lang, Lang::Wgsl | Lang::Hlsl) {
                    self.delay(i, &mut args);
                }
                if inst.results.len() == 2 && matches!(op, Op::Modf | Op::Frexp | Op::MulWide) {
                    self.pair(i, &args);
                    return;
                }
                if op == Op::TexFootprint {
                    self.footprint(i, &args);
                    return;
                }
                let is_read = matches!(
                    op,
                    Op::TexSample | Op::TexGather | Op::TexLoad | Op::BufLoadStatus
                );
                if inst.results.len() == 2 && is_read {
                    self.with_status(i, &args);
                    return;
                }
                let e = self.instruction(i, &args);
                self.bind(i, e);
            }
        }
    }

    /// Puts an operand into a variable if a compiler would refuse the instruction because of its constants.
    ///
    /// WGSL and HLSL do not allow an integer to be divided by a constant zero.
    /// WGSL also refuses shifts by too many bits, and expressions of constants whose result is not finite.
    /// While a shader runs, all of these have a result.
    fn delay(&mut self, i: InstId, args: &mut [Expr]) {
        let body = self.body();
        let inst = &body.insts[i];
        let vals = body.args(i);
        let (Some(v), Some(&last)) = (body.result(i), vals.last()) else {
            return;
        };
        let constant = |a: Val| match a.operand::<ConstId>() {
            Operand::Const(c) => !matches!(self.m.consts.get(c), Const::Global(_)),
            Operand::Value(v) => self.frame.constant.contains(&v),
        };
        let all = vals.iter().all(|&a| constant(a));
        if matches!(
            inst.op,
            Op::Make | Op::Splat | Op::Swizzle | Op::Elem | Op::Field
        ) {
            if all && self.frame.plan.inline[v] {
                self.frame.constant.insert(v);
            }
            return;
        }
        let number = self.m.ty(body.values[v]).scalar().is_some();
        if !number || inst.op.effect() != Effect::Pure {
            return;
        }
        let ty = self.val_type(body, last);
        let refused = match inst.op {
            Op::Div | Op::Rem => {
                ty.scalar().is_some_and(Scalar::is_int) && self.has_constant(last, |n| n == 0)
            }
            Op::Shl | Op::Shr => {
                let bits = self
                    .val_type(body, vals[0])
                    .scalar()
                    .map_or(32, Scalar::bits);
                self.has_constant(last, |n| n >= bits as u64)
            }
            _ => false,
        };
        let wgsl = self.lang == Lang::Wgsl;
        let divides = matches!(inst.op, Op::Div | Op::Rem);
        if wgsl && all || refused && (wgsl || divides) {
            let name = self.namer.temp();
            let ty = self.shape_name(ty);
            let k = args.len() - 1;
            let var = if wgsl { "var " } else { "" };
            let d = self.declare_text(&ty, &name);
            self.put(text!("{var}{d} = {};", args[k].text));
            args[k] = Expr::atom(name);
        }
    }
    /// Whether a value that stands in the text as constants, or is made from some, has a number with a property.
    fn has_constant(&self, v: Val, property: impl Fn(u64) -> bool) -> bool {
        let body = self.body();
        let mut open = List::from([v]);
        while let Some(v) = open.pop() {
            let c = match v.operand::<ConstId>() {
                Operand::Const(c) => self.m.consts.get(c),
                Operand::Value(v) => {
                    if self.frame.plan.inline[v]
                        && let Some(d) = self.frame.plan.defs[v]
                        && matches!(body.insts[d].op, Op::Make | Op::Splat)
                    {
                        open.extend(body.args(d).iter().copied());
                    }
                    continue;
                }
            };
            match c {
                Const::Scalar(_, n) if property(*n) => return true,
                Const::Zero(_) if property(0) => return true,
                Const::Composite(_, parts) => open.extend(parts.iter().map(|&c| Val::constant(c))),
                _ => {}
            }
        }
        false
    }

    fn is_unused(&self, i: InstId) -> bool {
        self.body().insts[i]
            .results
            .iter()
            .all(|v| self.frame.plan.uses[v] == 0)
    }

    /// Gives the result of an instruction its text: in place, or as a new name.
    pub fn bind(&mut self, i: InstId, e: Expr) {
        let body = self.body();
        let Some(v) = body.result(i) else {
            // A barrier that neither waits nor orders any memory has no text.
            if !e.text.is_empty() {
                self.put(text!("{};", e.text));
            }
            return;
        };
        let address = matches!(
            self.m.ty(body.values[v]),
            Type::Ptr { space, .. } if space != Space::Device
        );
        let plan = &self.frame.plan;
        let short = e.text.len() <= LONG || plan.whole[v];
        // See `place`.
        let is_known = self.lang == Lang::Glsl
            && body.insts[i].op == Op::IntToPtr
            && body.args(i)[0].as_value().is_none();
        if plan.inline[v] && (short || address || e.is_word()) && !is_known {
            self.frame.values.insert(v, e);
        } else if self.frame.plan.uses[v] == 0 {
            self.put(text!("{};", e.text));
        } else {
            let precise = self.is_precise(&body.insts[i]);
            self.name_value(v, e, precise);
        }
    }

    /// Declares a name that holds a value from now on.
    pub fn name_value(&mut self, v: ValueId, e: Expr, precise: bool) {
        let body = self.body();
        let name = self.new_name(v);
        let ty = body.values[v];
        let how = match self.m.ty(ty) {
            // What stands for a pointer is its target, and so what is noted there is about the target.
            Type::Ptr { .. } => Stored::default(),
            _ => Stored {
                native: None,
                atomic: false,
                ..e.stored
            },
        };
        let init = self.as_value(&e, ty);
        let init = self.handed_over(ty, init);
        let d = self.declare(ty, &name, how);
        let var = if self.lang == Lang::Wgsl { "var " } else { "" };
        let precise = if precise { "precise " } else { "" };
        self.put_value(Some(ty), Some(&text!("{var}{precise}{d}")), &name, &init);
        let e = self.held(Expr::atom(name).stored(how), ty);
        self.frame.values.insert(v, e);
    }
    /// The text that puts a value into a variable. A pointer to device memory is kept as its target.
    pub fn as_value(&mut self, e: &Expr, ty: TypeId) -> Text {
        match self.m.ty(ty) {
            Type::Ptr { .. } => self.address(e),
            _ => e.text.clone(),
        }
    }
    /// The other way round: a variable with a device pointer stands for the target of the pointer.
    pub fn held(&mut self, e: Expr, ty: TypeId) -> Expr {
        match self.m.ty(ty) {
            Type::Ptr {
                to,
                space: Space::Device,
            } => {
                let how = self.device_target(to);
                match self.lang {
                    Lang::Glsl => references::target(&e, how),
                    _ if how.is_bare => e.stored(how),
                    _ => Expr::deref(&e).stored(how),
                }
            }
            Type::Ptr {
                space: Space::Shared,
                ..
            } if self.lang == Lang::Metal => Expr::deref(&e),
            _ => e,
        }
    }
    fn new_name(&mut self, v: ValueId) -> Text {
        match self.body().names.get(&v) {
            Some(&n) => {
                let hint = self.names.get(n);
                self.namer.fresh(hint)
            }
            None => self.namer.temp(),
        }
    }
    pub fn address(&mut self, e: &Expr) -> Text {
        if self.lang != Lang::Glsl && !e.stored.is_bare {
            return match (e.pointer(), e.stored.cast) {
                (Some(p), _) => p.into(),
                (None, Some(t)) => text!("({})&{}", self.type_name(t), e.primary()),
                (None, None) => text!("&{}", e.primary()),
            };
        }
        references::pointer_to(e).unwrap_or_else(|| {
            self.unsupported("a pointer to a part of a value in GLSL");
            "0".into()
        })
    }

    /// The text of an operand.
    pub fn val(&mut self, v: Val) -> Expr {
        match v.operand::<ConstId>() {
            Operand::Const(c) if self.has_name(c) => Expr::atom(self.named_constant(c)),
            Operand::Const(c) => self.constant(c),
            Operand::Value(v) => {
                match self.frame.values.get(&v).cloned() {
                    Some(e) => e,
                    None => {
                        // Broken IR, not the fault of the shader.
                        self.diags.push(Diag::new(
                            slag_base::Severity::Error,
                            slag_base::Code::INTERNAL,
                            self.span,
                            text!("the text emitter met a value before its definition"),
                        ));
                        Expr::atom("0")
                    }
                }
            }
        }
    }

    /// Whether a constant is declared outside of functions, and not written where it is used.
    fn has_name(&self, c: ConstId) -> bool {
        // Compilers of GLSL crash on a constant struct or array with an address in every function but `main`.
        let is_fragile = |t| {
            let has_parts = matches!(self.m.ty(t), Type::Struct(_) | Type::Array { .. });
            self.lang == Lang::Glsl && has_parts && self.extents[t].has_address
        };
        // Lists of values are long, and HLSL has them only in declarations.
        let is_list = |t| match self.m.ty(t) {
            Type::Array { .. } => true,
            Type::Struct(_) => self.lang == Lang::Hlsl,
            _ => false,
        };
        match *self.m.consts.get(c) {
            Const::Composite(t, _) => is_list(t) || is_fragile(t),
            Const::Zero(t) | Const::Undef(t) => {
                let has_matrix = is_list(t) && self.extents[t].has_matrix;
                self.lists_zeros(t) || is_fragile(t) || has_matrix
            }
            _ => false,
        }
    }
    /// The text of a value for a variable. What holds a list goes through a function, unless it was just made.
    ///
    /// Apple's compiler loses its way when a variable gets a list directly from a constant or from another variable, and says nothing.
    /// What the shader then finds in the list with an index of its own can be zero, or come from the list of another branch.
    /// It does not when a function hands the list over.
    pub fn handed_over(&mut self, ty: TypeId, text: Text) -> Text {
        if self.lang != Lang::Metal || !self.extents[ty].has_list {
            return text;
        }
        self.new_value(text)
    }
    /// The text of a value of its own, in Metal's language. A variable or a constant is copied by a function.
    fn new_value(&mut self, text: Text) -> Text {
        // A list of values and a call end like this. So can the way to something in memory, but that begins with a sign.
        if text.ends_with([')', '}']) && !text.starts_with(['*', '(']) {
            return text;
        }
        let copy = self.helper("copy", |name| {
            text!("template<typename T>\nT {name}(T from)\n{{\n    return from;\n}}\n")
        });
        text!("{copy}({text})")
    }

    /// The text of an operand that leads an instruction to memory.
    ///
    /// Compilers of GLSL calculate a constant address, and then they do not know any more what is behind it.
    /// So such an address gets a name. One that is made from a number always has one, because they also crash on structs with it.
    fn place(&mut self, v: Val) -> Expr {
        let ty = self.type_id_of(self.body(), v);
        match (v.as_const::<ConstId>(), ty) {
            (Some(c), Some(t))
                if self.lang == Lang::Glsl && matches!(self.m.ty(t), Type::Ptr { .. }) =>
            {
                let name = Expr::atom(self.named_constant(c));
                self.held(name, t)
            }
            _ => self.val(v),
        }
    }

    // Variables.

    fn var(&mut self, i: InstId) {
        if !self.frame.plan.late.contains_key(&i) && !self.is_unused(i) {
            self.declare_var(i, None);
        }
    }
    fn declare_var(&mut self, var: InstId, value: Option<Val>) {
        let body = self.body();
        let inst = &body.insts[var];
        let v = body.result(var).expect("a variable is a value");
        let Type::Ptr { to, .. } = self.m.ty(body.values[v]) else {
            return;
        };
        let init = value.map(|v| {
            let e = self.val(v);
            self.checked(&e, to);
            let text = self.as_value(&e, to);
            self.handed_over(to, text)
        });
        let hint = self.names.get(slag_base::Name(inst.data));
        let name = if hint.is_empty() {
            self.new_name(v)
        } else {
            self.namer.fresh(hint)
        };
        let d = self.declare(to, &name, Stored::default());
        let var = if self.lang == Lang::Wgsl { "var " } else { "" };
        match init {
            Some(init) => self.put_value(Some(to), Some(&text!("{var}{d}")), &name, &init),
            None => self.put(text!("{var}{d};")),
        }
        self.frame.values.insert(v, Expr::atom(name));
    }
    /// Reports a copy between two declarations of what is one type in the IR.
    fn checked(&mut self, e: &Expr, ty: TypeId) {
        if matches!(self.m.ty(ty), Type::Array { stride, .. } | Type::LateArray { stride, .. } if stride != 0)
            && !matches!(e.stored.abi, Abi::Value | Abi::Shared)
        {
            self.unsupported("copying a whole array out of a buffer");
        }
    }
    /// The value in a place.
    pub fn load(&mut self, place: &Expr, ty: TypeId) -> Expr {
        let t = self.m.ty(ty);
        let how = place.stored;
        if how.atomic && matches!(t, Type::Scalar(_)) {
            let a = self.address(place);
            return Expr::call("atomicLoad", &[a]);
        }
        if let Type::Struct(s) = t
            && self.lang == Lang::Wgsl
            && self.atomic_structs.contains(&s)
        {
            self.unsupported("copying a struct with fields that are used atomically");
        }
        if how.address && matches!(t, Type::Ptr { .. }) {
            let name = self.type_name(ty);
            let e = Expr::new(text!("({name}){}", place.at(Prec::Prefix)), Prec::Prefix);
            return self.held(e, ty);
        }
        if how.atomic && matches!(t, Type::Array { .. }) {
            let copy = self.namer.temp();
            let d = self.declare(ty, &copy, Stored::default());
            self.put(text!("var {d};"));
            let copy = Expr::atom(copy);
            self.copy_atomics(place, &copy, t, true);
            return copy;
        }
        if how.packed && matches!(t, Type::Vector(..)) {
            let name = self.type_name(ty);
            return Expr::call(&name, &[place.arg(self.lang)]);
        }
        if let Some(native) = how.native {
            let mut e = place.clone();
            e.stored = Stored::default();
            return if t.scalar() == Some(native) {
                e
            } else {
                let name = self.type_name(ty);
                Expr::call(&name, &[e.arg(self.lang)])
            };
        }
        self.held(place.clone(), ty)
    }
    fn store(&mut self, place: &Expr, value: &Expr, v: Val) {
        let body = self.body();
        let how = place.stored;
        let ty = self.val_type(body, v);
        if how.atomic {
            let mut value = value.clone();
            if let Type::Array { .. } = ty {
                // Only what is in a variable can be indexed by another variable.
                let copy = self.namer.temp();
                self.put(text!("var {copy} = {};", value.text));
                value = Expr::atom(copy);
            }
            self.copy_atomics(place, &value, ty, false);
            return;
        }
        if let Some(native) = how.native
            && let Some(s) = ty.scalar()
            && s != native
        {
            let name = self.shape_name(super::ops::with_scalar(ty, native));
            let e = Expr::call(&name, &[value.arg(self.lang)]);
            self.put(text!("{} = {};", place.text, e.text));
            return;
        }
        let value = match ty {
            Type::Ptr { .. } if how.address => text!("ulong({})", self.address(value)),
            Type::Ptr { .. } => self.address(value),
            _ => value.text.clone(),
        };
        // A copy onto itself changes nothing. DXC never ends when it is the only thing that happens to a variable.
        if value == place.text {
            return;
        }
        let ty = self.type_id_of(body, v);
        let value = ty.map_or(value.clone(), |t| self.handed_over(t, value));
        self.put_value(ty, None, &place.text, &value);
    }
    /// The number of the type of an operand, which scalar constants do not have.
    fn type_id_of(&self, body: &Body<Target>, v: Val) -> Option<TypeId> {
        match v.operand::<ConstId>() {
            Operand::Value(v) => Some(body.values[v]),
            Operand::Const(c) => match self.m.consts.get(c) {
                Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => Some(*t),
                _ => None,
            },
        }
    }
    /// Copies between a place that WGSL reaches only through atomic functions and a value of the same shape.
    fn copy_atomics(&mut self, place: &Expr, value: &Expr, t: Type, loads: bool) {
        if let Type::Array { elem, len, stride } = t {
            if stride != 0 {
                self.unsupported("copying a whole array out of a buffer");
            }
            let k = self.namer.temp();
            self.put(text!(
                "for(var {k} : i32 = i32(0); {k} < i32({len}); {k} = {k} + i32(1))"
            ));
            self.open();
            let elem = self.m.ty(elem);
            self.copy_atomics(&place.index(&k), &value.index(&k), elem, loads);
            self.close();
            return;
        }
        let a = self.address(place);
        self.put(if loads {
            text!("{} = atomicLoad({a});", value.text)
        } else {
            text!("atomicStore({a}, {});", value.arg(self.lang))
        });
    }
    fn store_swizzle(&mut self, place: &Expr, s: Swizzle, v: &Expr) {
        if self.lang != Lang::Wgsl || s.len() == 1 {
            let e = Expr::new(
                text!("{}.{}", place.primary(), super::ops::swizzle_text(s)),
                Prec::Postfix,
            );
            self.put(text!("{} = {};", e.text, v.text));
            return;
        }
        // WGSL cannot assign to several components at once.
        for (k, c) in s.iter().enumerate() {
            let (to, from) = (super::ops::LETTERS[c as usize], super::ops::LETTERS[k]);
            self.put(text!("{}.{to} = {}.{from};", place.primary(), v.primary()));
        }
    }
    /// A vector in the form in which a store to a part of it leaves the other components alone.
    ///
    /// Metal's compiler loads and stores the whole vector to change a part of it, unless the vector is packed.
    /// In memory that threads share, this undoes what another thread has stored in the other components in the meantime.
    fn in_parts(&mut self, vector: &str, place: Type) -> Option<Expr> {
        let Type::Ptr { to, space } = place else {
            return None;
        };
        let space = match space {
            Space::Shared => "threadgroup",
            Space::Storage | Space::Device => "device",
            _ => return None,
        };
        if self.lang != Lang::Metal {
            return None;
        }
        let name = self.shape_name(self.m.ty(to));
        let e = text!("*({space} packed_{name}*)&{vector}");
        Some(Expr::new(e, Prec::Prefix))
    }
    /// Changes a part of a copy.
    fn with(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        let args: List<Expr> = body.args(i).iter().map(|&a| self.val(a)).collect();
        let v = body.result(i).expect("a changed copy is a value");
        self.name_value(v, args[0].clone(), false);
        let copy = self.frame.values[&v].clone();
        let ty = self.val_type(body, body.args(i)[0]);
        let last = body.args(i)[args.len() - 1];
        match inst.op {
            Op::WithField => {
                let place = self.field(&copy, ty, inst.data);
                self.store(&place, &args[1], last);
            }
            Op::WithElem if matches!(ty, Type::CoopMat { .. }) => {
                self.set_in_matrix(&copy, &args[1], &args[2]);
            }
            Op::WithElem => {
                let index = body.args(i)[1];
                let place = self.element_of(&copy, ty, &args[1], index);
                self.store(&place, &args[2], last);
            }
            _ => self.store_swizzle(&copy, Swizzle(inst.data), &args[1]),
        }
    }

    // Calls.

    fn call(&mut self, i: InstId) {
        let body = self.body();
        let callee = FuncId(body.insts[i].data);
        let mut args: List<Text> = List::new();
        for &a in body.args(i) {
            let e = self.val(a);
            let ty = self.val_type(body, a);
            if self
                .type_id_of(body, a)
                .is_some_and(|t| self.is_by_reference(callee, t))
            {
                // The function may change what the value comes from, and a reference would see it.
                let value = self.new_value(e.arg(self.lang));
                args.push(value);
                continue;
            }
            args.push(match ty {
                Type::Ptr { space, .. }
                    if space == Space::Device || matches!(self.lang, Lang::Metal | Lang::Wgsl) =>
                {
                    self.address(&e)
                }
                _ => e.arg(self.lang),
            });
        }
        for h in self.hidden.get(&callee).cloned().unwrap_or_default() {
            let a = self.hidden_argument(h);
            args.push(a);
        }
        let name = self.functions.get(&callee).cloned().unwrap_or_default();
        let e = Expr::call(&own::called(self.lang, &name), &args);
        if body.insts[i].results.is_empty() || self.is_unused(i) {
            self.put(text!("{};", e.text));
            return;
        }
        let ty = body.values[body.insts[i].results.at(0)];
        let e = self.held(e, ty);
        self.bind(i, e);
    }

    // Regions.

    fn exit(&self, target: InstId) -> Exit {
        self.frame.targets.get(&target).cloned().unwrap_or_default()
    }
    /// The variables that a jump out of `target` fills. Those of results without a use are empty.
    pub fn results_of(&self, target: InstId) -> List<Text> {
        self.exit(target).results
    }
    /// Declares a variable without a value.
    fn declare_empty(&mut self, v: ValueId) -> Text {
        let name = self.new_name(v);
        let ty = self.body().values[v];
        let d = self.declare(ty, &name, Stored::default());
        let var = if self.lang == Lang::Wgsl { "var " } else { "" };
        self.put(text!("{var}{d};"));
        self.stand_for(v, &name);
        name
    }
    /// Reads `v` from a variable from now on.
    pub fn stand_for(&mut self, v: ValueId, name: &str) {
        let e = self.held(Expr::atom(name), self.body().values[v]);
        self.frame.values.insert(v, e);
    }
    pub fn declare_result(&mut self, i: InstId) -> Text {
        let v = self.body().insts[i].results.at(0);
        self.declare_empty(v)
    }
    pub fn declare_result_of(&mut self, v: ValueId) -> Text {
        self.declare_empty(v)
    }
    /// Declares the variables that jumps out of an instruction fill.
    fn declare_results(&mut self, i: InstId) {
        let results = self.body().insts[i].results;
        let mut names = List::new();
        for v in results.iter() {
            // A name is kept for unused results, so that the jumps still fit. It gets no declaration.
            names.push(if self.frame.plan.uses[v] == 0 {
                Text::new()
            } else {
                self.result_variable(v)
            });
        }
        self.frame.targets.insert(
            i,
            Exit {
                results: names,
                ..Exit::default()
            },
        );
    }
    /// Gives several variables their values as if at the same time.
    fn assign(&mut self, names: &[Text], values: &[Val]) {
        let body = self.body();
        let mut moves: List<(Text, Text, Option<TypeId>)> = List::new();
        for (name, &v) in names.iter().zip(values) {
            let undefined = v
                .as_const::<ConstId>()
                .is_some_and(|c| matches!(self.m.consts.get(c), Const::Undef(_)));
            let e = self.val(v);
            let text = match self.val_type(body, v) {
                Type::Ptr { .. } => self.address(&e),
                _ => e.text,
            };
            if name.is_empty() || undefined || *name == text {
                continue;
            }
            let ty = self.type_id_of(body, v);
            let text = ty.map_or(text.clone(), |t| self.handed_over(t, text));
            moves.push((name.clone(), text, ty));
        }
        // An assignment may destroy what a later one reads. One that nobody waits for goes first.
        // When all wait for each other, a copy breaks the circle.
        while !moves.is_empty() {
            let free = (0..moves.len()).find(|&k| {
                moves
                    .iter()
                    .enumerate()
                    .all(|(j, (_, text, _))| j == k || !super::expr::mentions(text, &moves[k].0))
            });
            let k = match free {
                Some(k) => k,
                None => {
                    let name = moves[0].0.clone();
                    let at = names.iter().position(|n| *n == name).unwrap_or(0);
                    let copy = self.namer.temp();
                    let d = match values[at].as_value() {
                        Some(v) => self.declare(body.values[v], &copy, Stored::default()),
                        None => text!("{copy}"),
                    };
                    let var = if self.lang == Lang::Wgsl { "var " } else { "" };
                    let ty = moves[0].2;
                    let text = ty.map_or(name.clone(), |t| self.handed_over(t, name.clone()));
                    self.put_value(ty, Some(&text!("{var}{d}")), &copy, &text);
                    for (_, text, _) in moves.iter_mut() {
                        *text = replace_word(text, &name, &copy);
                    }
                    0
                }
            };
            let (name, text, ty) = moves.remove(k);
            self.put_value(ty, None, &name, &text);
        }
    }

    /// Writes an `if` as an operator, which also leaves out the second operand when the first one decides.
    fn operator_if(&mut self, i: InstId, l: Logic) {
        let body = self.body();
        let c = self.val(body.args(i)[0]);
        let Some((&last, before)) = body.insts_of(l.rest).split_last() else {
            return;
        };
        for &k in before {
            self.inst(k);
        }
        let x = self.val(body.args(last)[0]);
        let (sign, prec) = if l.or {
            ("||", Prec::Or)
        } else {
            ("&&", Prec::And)
        };
        let e = Expr::infix(self.lang, sign, prec, &c, &x);
        self.bind(i, e);
    }

    fn if_(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        let c = self.val(body.args(i)[0]);
        self.declare_results(i);
        let [then, other] = [inst.regions.at(0), inst.regions.at(1)];
        if !(self.is_empty(i, then) && self.is_empty(i, other)) {
            self.hint(inst);
        }
        if self.is_empty(i, then) {
            if self.is_empty(i, other) {
                return;
            }
            let not = Expr::new(text!("!{}", c.primary()), Prec::Prefix);
            self.put(text!("if({})", not.text));
            self.open();
            self.region(other);
            self.close();
            return;
        }
        self.put(text!("if({})", c.text));
        self.open();
        self.region(then);
        self.close();
        if !self.is_empty(i, other) {
            self.put("else");
            self.open();
            self.region(other);
            self.close();
        }
    }
    /// Whether a region of `i` would be written as nothing.
    fn is_empty(&self, i: InstId, r: RegionId) -> bool {
        let body = self.body();
        let &[only] = body.insts_of(r) else {
            return false;
        };
        let inst = &body.insts[only];
        inst.op == Op::Break
            && inst.data == i.0
            && body.insts[i]
                .results
                .iter()
                .all(|v| self.frame.plan.uses[v] == 0)
    }
    /// Writes the hint of the source for a jump, in the languages that have such hints.
    fn hint(&mut self, inst: &Inst) {
        use body::flags::*;
        // Both forms use the lowest bits.
        let known = match inst.op {
            Op::Loop => [
                (UNROLL, "unroll", "unroll"),
                (KEEP_LOOP, "loop", "dont_unroll"),
            ],
            _ => [
                (BRANCH, "branch", "dont_flatten"),
                (FLATTEN, "flatten", "flatten"),
            ],
        };
        let Some((_, hlsl, glsl)) = known.into_iter().find(|k| inst.flags & k.0 != 0) else {
            return;
        };
        match self.lang {
            Lang::Hlsl => self.put(text!("[{hlsl}]")),
            Lang::Glsl => {
                self.extension("GL_EXT_control_flow_attributes");
                self.put(text!("[[{glsl}]]"));
            }
            _ => {}
        }
    }

    /// Finds the first value of a `switch` that is equal to `x`, and gives its number or -1.
    fn number_of_case(&mut self, i: InstId, x: &Expr, ty: Type) -> Expr {
        let body = self.body();
        let (given, found) = (self.namer.temp(), self.namer.temp());
        let name = self.shape_name(ty);
        self.put(text!("{name} {given} = {};", x.text));
        self.put(text!("int {found} = -1;"));
        let given = Expr::atom(given);
        let cases = body.cases_of(i).iter();
        let values = cases.flat_map(|case| body.args.slice(case.values));
        for (k, &v) in values.enumerate() {
            let v = self.val(v);
            let same = Expr::infix(self.lang, "==", Prec::Equality, &given, &v);
            self.put(text!("if({}) {found} = {k};", same.text));
        }
        Expr::atom(found)
    }

    fn switch(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        let mut x = self.val(body.args(i)[0]);
        let ty = self.val_type(body, body.args(i)[0]);
        // GLSL takes only numbers of 32 bits here, so they are the numbers of the values.
        let is_counted = self.lang == Lang::Glsl && ty.scalar().is_some_and(|s| s.bits() != 32);
        if is_counted {
            x = self.number_of_case(i, &x, ty);
        }
        let mut count = 0;
        self.declare_results(i);
        self.hint(inst);
        self.put(text!("switch({})", x.text));
        self.put("{");
        for (case, r) in body.cases_of(i).iter().zip(inst.regions.iter()) {
            // Nothing leads to a region without a value.
            if case.values.is_empty() && !case.default {
                continue;
            }
            let mut labels: List<Text> = List::new();
            for &v in body.args.slice(case.values) {
                labels.push(match is_counted {
                    true => text!("{count}"),
                    false => self.val(v).text,
                });
                count += 1;
            }
            if self.lang == Lang::Wgsl {
                if case.default {
                    labels.push("default".into());
                }
                let mut all = Text::new();
                for (k, l) in labels.iter().enumerate() {
                    all.push_str(if k > 0 { ", " } else { "" });
                    all.push_str(l);
                }
                self.put(if labels.len() == 1 && case.default {
                    "default :".into()
                } else {
                    text!("case {all} :")
                });
            } else {
                for l in &labels {
                    self.put(text!("case {l}:"));
                }
                if case.default {
                    self.put("default:");
                }
            }
            self.indent += 1;
            self.open();
            self.region(r);
            self.close();
            self.indent -= 1;
        }
        self.put("}");
    }

    fn loop_(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        let [first, step] = [inst.regions.at(0), inst.regions.at(1)];
        let args: List<Expr> = body.args(i).iter().map(|&a| self.val(a)).collect();
        let mut params = List::new();
        for ((v, e), &a) in body.regions[first]
            .params
            .iter()
            .zip(&args)
            .zip(body.args(i))
        {
            let undefined = a
                .as_const::<ConstId>()
                .is_some_and(|c| matches!(self.m.consts.get(c), Const::Undef(_)));
            if undefined {
                params.push(self.declare_empty(v));
            } else {
                self.name_value(v, e.clone(), false);
                let known = self.frame.values[&v].clone();
                params.push(self.as_value(&known, body.values[v]));
            }
        }
        self.declare_loop_results(i, first, &params);

        // The step is written at every jump to it. A long one would make the text grow with each jump,
        // so then it is written once at the start of the loop and skipped the first time.
        let jumps = self.jumps_to(i, first);
        let insts = body.insts_of(step);
        let long =
            insts.len() > SHORT_STEP || insts.iter().any(|&s| !body.insts[s].regions.is_empty());
        let once = jumps > 1 && long;
        let mut started = Text::new();
        let mut step_params = List::new();
        if once {
            for v in body.regions[step].params.iter() {
                step_params.push(self.declare_empty(v));
            }
            started = self.namer.temp();
            let d = match self.lang {
                Lang::Wgsl => text!("var {started} : bool"),
                _ => text!("bool {started}"),
            };
            self.put(text!("{d} = false;"));
        }
        if let Some(exit) = self.frame.targets.get_mut(&i) {
            exit.params = params;
            exit.step = once.then_some(step_params);
        }
        self.hint(inst);
        self.put("for(;;)");
        self.open();
        if once {
            self.put(text!("if({started})"));
            self.open();
            self.region(step);
            self.close();
            self.put(text!("{started} = true;"));
        }
        self.region(first);
        self.close();
    }
    /// Declares the results of a loop.
    ///
    /// A result that is the same parameter at every way out needs no variable, because the one of the parameter keeps its value after the loop.
    fn declare_loop_results(&mut self, i: InstId, first: RegionId, params: &[Text]) {
        let body = self.body();
        let ways_out = self.ways_out(i, first);
        let mut names = List::new();
        for (k, v) in body.insts[i].results.iter().enumerate() {
            let mut given = ways_out.iter().map(|&b| body.args(b)[k].as_value());
            let same = given
                .next()
                .flatten()
                .filter(|&p| given.all(|g| g == Some(p)));
            let param = body.regions[first]
                .params
                .iter()
                .position(|p| Some(p) == same);
            names.push(if self.frame.plan.uses[v] == 0 {
                Text::new()
            } else if let (Some(at), Some(p)) = (param, same) {
                let e = self.frame.values[&p].clone();
                self.frame.values.insert(v, e);
                params[at].clone()
            } else {
                self.result_variable(v)
            });
        }
        self.frame.targets.insert(
            i,
            Exit {
                results: names,
                ..Exit::default()
            },
        );
    }
    /// The jumps inside a region that leave `i`.
    fn ways_out(&self, i: InstId, r: RegionId) -> List<InstId> {
        let body = self.body();
        let (mut out, mut open) = (List::new(), List::new());
        open.push(r);
        while let Some(r) = open.pop() {
            for &k in body.insts_of(r) {
                if body.insts[k].op == Op::Break && body.insts[k].data == i.0 {
                    out.push(k);
                }
                for inner in body.insts[k].regions.iter() {
                    open.push(inner);
                }
            }
        }
        out
    }
    /// Counts the jumps to the second region of a loop.
    fn jumps_to(&self, i: InstId, r: RegionId) -> usize {
        let body = self.body();
        let mut n = 0;
        let mut open: List<RegionId> = List::new();
        open.push(r);
        while let Some(r) = open.pop() {
            for &k in body.insts_of(r) {
                n += (body.insts[k].op == Op::Continue && body.insts[k].data == i.0) as usize;
                for inner in body.insts[k].regions.iter() {
                    open.push(inner);
                }
            }
        }
        n
    }
    fn continue_(&mut self, i: InstId) {
        let body = self.body();
        let target = InstId(body.insts[i].data);
        let exit = self.exit(target);
        let [first, step] = [
            body.insts[target].regions.at(0),
            body.insts[target].regions.at(1),
        ];
        let last = body.terminator(first) == Some(i);
        if let Some(params) = &exit.step {
            self.assign(params, body.args(i));
            if !last {
                self.put("continue;");
            }
            return;
        }
        // The parameters of the step get names here, because its statements follow immediately.
        // One that the step only passes on needs none if nothing in the step has a statement.
        let steps = body.insts_of(step);
        let next = steps.last().copied();
        let quiet = steps.iter().all(|&s| {
            Some(s) == next
                || body.result(s).is_some_and(|v| {
                    self.frame.plan.inline[v] && self.effect(body, s) == Effect::Pure
                })
        });
        for (v, &a) in body.regions[step].params.iter().zip(body.args(i)) {
            let e = self.val(a);
            if self.frame.plan.uses[v] == 0 {
                continue;
            }
            // A variable that is read in place may be changed by the step before the value is used.
            let passed = quiet
                && self.frame.plan.uses[v] == 1
                && next.is_some_and(|n| body.args(n).iter().any(|a| a.as_value() == Some(v)));
            let fixed = passed || a.as_value().is_none_or(|a| !self.frame.plan.inline[a]);
            if fixed {
                self.frame.values.insert(v, e);
            } else {
                self.name_value(v, e, false);
            }
        }
        if let Some(exit) = self.frame.targets.get_mut(&target) {
            exit.last = last;
        }
        self.region(step);
    }

    /// Ends a function that returns a value where the compiler of the text might expect a `return`.
    fn unreachable(&mut self, i: InstId) {
        let body = self.body();
        let f = &self.m.funcs[self.frame.func.expect("inside a function")];
        if matches!(self.m.ty(f.result), Type::Void) {
            return;
        }
        // The region that ends here, and what stands before its end.
        let insts = body
            .regions
            .iter()
            .map(|(r, _)| body.insts_of(r))
            .find(|l| l.last() == Some(&i))
            .unwrap_or(&[]);
        let before = insts.len().checked_sub(2).map(|k| insts[k]);
        if let Some(b) = before
            && body.insts[b].op.has_regions()
            && !self.is_left(b)
            // Some WGSL compilers do not see that an endless loop has no end.
            && !(self.lang == Lang::Wgsl && body.insts[b].op == Op::Loop)
        {
            return;
        }
        if let Some(t) = self.empty_output() {
            self.put(text!("return {t};"));
            return;
        }
        let zero = self.zero(f.result);
        let t = match zero.prec {
            Prec::Braces => {
                let name = self.namer.temp();
                let d = self.declare(f.result, &name, Stored::default());
                self.put(text!("{d} = {};", zero.text));
                name
            }
            _ => zero.text,
        };
        self.put(text!("return {t};"));
    }
    /// Whether some path reaches the end of an instruction.
    fn is_left(&self, i: InstId) -> bool {
        let body = self.body();
        let mut open: List<RegionId> = body.insts[i].regions.iter().collect();
        while let Some(r) = open.pop() {
            for &k in body.insts_of(r) {
                let inst = &body.insts[k];
                if inst.op == Op::Break && inst.data == i.0 {
                    return true;
                }
                open.extend(inst.regions.iter());
            }
        }
        false
    }
}

/// Replaces a name in a text wherever it is a whole word.
fn replace_word(text: &str, from: &str, to: &str) -> Text {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let mut out = Text::new();
    let mut rest = text;
    while let Some(at) = rest.find(from) {
        let end = at + from.len();
        let whole = !word(rest[..at].chars().next_back()) && !word(rest[end..].chars().next());
        out.push_str(&rest[..at]);
        out.push_str(if whole { to } else { from });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Whether an instruction uses what is behind its first operand, or goes on from there, if that is an address.
fn follows_address(op: Op) -> bool {
    op.gives_address()
        || matches!(op, Op::PtrOffset | Op::PtrCast)
        || matches!(op.effect(), Effect::Reads | Effect::Writes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_words_are_replaced() {
        assert_eq!(
            &*replace_word("i_0 + i_01 * f(i_0)", "i_0", "_S1"),
            "_S1 + i_01 * f(_S1)"
        );
    }
}
