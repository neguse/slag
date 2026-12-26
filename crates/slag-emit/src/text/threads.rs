//! Instructions between threads: atomics, barriers and waves.

use super::Emitter;
use super::expr::{Expr, Prec};
use super::globals::Hidden;
use super::literal;
use super::memory::Stored;
use super::texture::method;
use slag_base::{List, Text, text};
use slag_ir::*;

/// The functions of an instruction on waves, in the order MSL, WGSL, HLSL, GLSL, and the extension that GLSL needs.
/// An empty text means that the language has no such function.
type WaveRow = (Wave, [&'static str; 4], &'static str);

#[rustfmt::skip]
const WAVES: &[WaveRow] = &[
    (Wave::IsFirstLane, ["simd_is_first", "subgroupElect", "WaveIsFirstLane", "subgroupElect"], "basic"),
    (Wave::AnyTrue, ["simd_any", "subgroupAny", "WaveActiveAnyTrue", "subgroupAny"], "vote"),
    (Wave::AllTrue, ["simd_all", "subgroupAll", "WaveActiveAllTrue", "subgroupAll"], "vote"),
    (Wave::AllEqual, ["", "", "WaveActiveAllEqual", "subgroupAllEqual"], "vote"),
    (Wave::Ballot, ["", "subgroupBallot", "WaveActiveBallot", "subgroupBallot"], "ballot"),
    (Wave::CountTrue, ["", "", "WaveActiveCountBits", ""], "ballot"),
    (Wave::Sum, ["simd_sum", "subgroupAdd", "WaveActiveSum", "subgroupAdd"], "arithmetic"),
    (Wave::Product, ["simd_product", "subgroupMul", "WaveActiveProduct", "subgroupMul"], "arithmetic"),
    (Wave::Min, ["simd_min", "subgroupMin", "WaveActiveMin", "subgroupMin"], "arithmetic"),
    (Wave::Max, ["simd_max", "subgroupMax", "WaveActiveMax", "subgroupMax"], "arithmetic"),
    (Wave::And, ["simd_and", "subgroupAnd", "WaveActiveBitAnd", "subgroupAnd"], "arithmetic"),
    (Wave::Or, ["simd_or", "subgroupOr", "WaveActiveBitOr", "subgroupOr"], "arithmetic"),
    (Wave::Xor, ["simd_xor", "subgroupXor", "WaveActiveBitXor", "subgroupXor"], "arithmetic"),
    (Wave::PrefixSum, ["simd_prefix_exclusive_sum", "subgroupExclusiveAdd", "WavePrefixSum", "subgroupExclusiveAdd"], "arithmetic"),
    (Wave::PrefixProduct, ["simd_prefix_exclusive_product", "subgroupExclusiveMul", "WavePrefixProduct", "subgroupExclusiveMul"], "arithmetic"),
    (Wave::PrefixCountTrue, ["", "", "WavePrefixCountBits", ""], "ballot"),
    (Wave::PrefixMin, ["", "", "", "subgroupExclusiveMin"], "arithmetic"),
    (Wave::PrefixMax, ["", "", "", "subgroupExclusiveMax"], "arithmetic"),
    (Wave::PrefixAnd, ["", "", "", "subgroupExclusiveAnd"], "arithmetic"),
    (Wave::PrefixOr, ["", "", "", "subgroupExclusiveOr"], "arithmetic"),
    (Wave::PrefixXor, ["", "", "", "subgroupExclusiveXor"], "arithmetic"),
    (Wave::InclusiveSum, ["simd_prefix_inclusive_sum", "subgroupInclusiveAdd", "", "subgroupInclusiveAdd"], "arithmetic"),
    (Wave::InclusiveProduct, ["simd_prefix_inclusive_product", "subgroupInclusiveMul", "", "subgroupInclusiveMul"], "arithmetic"),
    (Wave::InclusiveMin, ["", "", "", "subgroupInclusiveMin"], "arithmetic"),
    (Wave::InclusiveMax, ["", "", "", "subgroupInclusiveMax"], "arithmetic"),
    (Wave::InclusiveAnd, ["", "", "", "subgroupInclusiveAnd"], "arithmetic"),
    (Wave::InclusiveOr, ["", "", "", "subgroupInclusiveOr"], "arithmetic"),
    (Wave::InclusiveXor, ["", "", "", "subgroupInclusiveXor"], "arithmetic"),
    (Wave::ReadFirst, ["simd_broadcast_first", "subgroupBroadcastFirst", "WaveReadLaneFirst", "subgroupBroadcastFirst"], "ballot"),
    (Wave::ReadLane, ["simd_shuffle", "subgroupShuffle", "WaveReadLaneAt", "subgroupShuffle"], "shuffle"),
    (Wave::Shuffle, ["simd_shuffle", "subgroupShuffle", "WaveReadLaneAt", "subgroupShuffle"], "shuffle"),
    (Wave::Rotate, ["simd_shuffle_rotate_down", "", "", "subgroupRotate"], "rotate"),
    (Wave::Match, ["", "", "WaveMatch", "subgroupPartitionNV"], ""),
    (Wave::QuadReadX, ["", "quadSwapX", "QuadReadAcrossX", "subgroupQuadSwapHorizontal"], "quad"),
    (Wave::QuadReadY, ["", "quadSwapY", "QuadReadAcrossY", "subgroupQuadSwapVertical"], "quad"),
    (Wave::QuadReadDiagonal, ["", "quadSwapDiagonal", "QuadReadAcrossDiagonal", "subgroupQuadSwapDiagonal"], "quad"),
    (Wave::QuadReadLane, ["quad_shuffle", "", "QuadReadLaneAt", "subgroupQuadBroadcast"], "quad"),
    (Wave::QuadAny, ["quad_any", "", "QuadAny", ""], ""),
    (Wave::QuadAll, ["quad_all", "", "QuadAll", ""], ""),
];

/// Which threads of a wave an operation combines when it does not combine all.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Partly {
    Set,
    Clusters,
}

/// The function that combines only some threads. `whole` is the name of the one for all.
fn partly_name(lang: Lang, w: Wave, whole: &str, partly: Partly) -> Option<Text> {
    let glsl = whole.strip_prefix("subgroup");
    match (lang, partly) {
        (Lang::Glsl, Partly::Set) => Some(text!("subgroupPartitioned{}NV", glsl?)),
        (Lang::Glsl, Partly::Clusters) if w.combination()?.part == Part::All => {
            Some(text!("subgroupClustered{}", glsl?))
        }
        (Lang::Hlsl, Partly::Set) => Some(Text::from(match w {
            Wave::PrefixSum => "WaveMultiPrefixSum",
            Wave::PrefixProduct => "WaveMultiPrefixProduct",
            Wave::PrefixAnd => "WaveMultiPrefixBitAnd",
            Wave::PrefixOr => "WaveMultiPrefixBitOr",
            Wave::PrefixXor => "WaveMultiPrefixBitXor",
            Wave::PrefixCountTrue => "WaveMultiPrefixCountBits",
            _ => return None,
        })),
        _ => None,
    }
}

/// The atomic functions of MSL take no other order.
const RELAXED: &str = "memory_order_relaxed";

/// The end of the names of atomic functions in MSL, WGSL, HLSL and GLSL.
fn atomic_name(op: Atomic) -> [&'static str; 4] {
    match op {
        Atomic::Load => ["load", "Load", "Or", "Or"],
        Atomic::Store => ["store", "Store", "Exchange", "Exchange"],
        Atomic::Exchange => ["exchange", "Exchange", "Exchange", "Exchange"],
        Atomic::CompareExchange => [
            "compare_exchange_weak",
            "CompareExchangeWeak",
            "CompareExchange",
            "CompSwap",
        ],
        Atomic::Add => ["fetch_add", "Add", "Add", "Add"],
        Atomic::Sub => ["fetch_sub", "Sub", "Add", "Add"],
        Atomic::And => ["fetch_and", "And", "And", "And"],
        Atomic::Or => ["fetch_or", "Or", "Or", "Or"],
        Atomic::Xor => ["fetch_xor", "Xor", "Xor", "Xor"],
        Atomic::Min => ["fetch_min", "Min", "Min", "Min"],
        Atomic::Max => ["fetch_max", "Max", "Max", "Max"],
    }
}

fn is_long(t: Type) -> bool {
    t.scalar().is_some_and(|s| s.is_int() && s.bits() == 64)
}

impl Emitter<'_> {
    /// Writes the atomic instructions that are statements in the language. Tells whether this was one.
    pub fn atomic_statement(&mut self, i: InstId) -> bool {
        let body = self.body();
        let inst = &body.insts[i];
        let op = Atomic::from_bits(inst.data);
        let swaps = op == Atomic::CompareExchange;
        let is_statement = match self.lang {
            Lang::Hlsl => true,
            Lang::Metal => swaps,
            Lang::Wgsl => swaps && inst.op == Op::Atomic,
            _ => false,
        };
        if !is_statement {
            return false;
        }
        if let Type::Texture(t) = self.val_type(body, body.args(i)[0]) {
            self.check_sampled_atomic(&t, op);
        }
        let args: List<Expr> = body.args(i).iter().map(|&a| self.val(a)).collect();
        let v = inst.results.at(0);
        let types: List<Type> = body
            .args(i)
            .iter()
            .map(|&a| self.val_type(body, a))
            .collect();
        match self.lang {
            Lang::Hlsl => self.interlocked(body, i, op, &args),
            Lang::Metal => {
                // The function may fail without a reason, and then it has to be called again.
                let compare = &args[args.len() - 1];
                let old = self.declare_result(i);
                let (call, seen) = if let Type::Texture(t) = types[0] {
                    let s = self.m.ty(t.elem).scalar().unwrap_or(Scalar::U32);
                    if s.is_float() {
                        self.lacks_atomic(op, &text!("a texture of {}", s.name()));
                    }
                    let four = super::types::vector_name(self.lang, s, 4);
                    let expected = self.namer.temp();
                    self.put(text!("{four} {expected} = {four}({});", compare.text));
                    let mut list = self.texel_args(&t, &args[1], types[1]);
                    list.push(text!("&{expected}"));
                    list.push(text!("{four}({})", args[2].text));
                    let e = method(&args[0], "atomic_compare_exchange_weak", &list);
                    (e.text, text!("{expected}.x"))
                } else {
                    self.put(text!("{old} = {};", compare.text));
                    if types.get(1).is_some_and(|t| is_long(*t)) {
                        self.lacks_atomic(op, "ulong");
                    }
                    let place = self.atomic_place(op, &args[0], types[0]);
                    let e = Expr::call(
                        "atomic_compare_exchange_weak_explicit",
                        &[
                            place,
                            text!("&{old}"),
                            args[1].text.clone(),
                            RELAXED.into(),
                            RELAXED.into(),
                        ],
                    );
                    (e.text, old.clone())
                };
                let same = Expr::infix(
                    self.lang,
                    "==",
                    Prec::Equality,
                    &Expr::atom(seen.clone()),
                    compare,
                );
                self.put(text!("while(!{call} && {})", same.at(Prec::Equality)));
                self.open();
                self.close();
                if seen != old {
                    self.put(text!("{old} = {seen};"));
                }
            }
            _ => {
                let place = self.address(&args[0]);
                let e = Expr::call(
                    "atomicCompareExchangeWeak",
                    &[place, args[2].arg(self.lang), args[1].arg(self.lang)],
                );
                let all = self.namer.temp();
                self.put(text!("var {all} = {};", e.text));
                let same = Expr::infix(
                    self.lang,
                    "==",
                    Prec::Equality,
                    &Expr::atom(text!("{all}.old_value")),
                    &args[2],
                );
                self.put(text!("while(!{all}.exchanged && ({}))", same.text));
                self.open();
                self.put(text!("{all} = {};", e.text));
                self.close();
                let e = Expr::new(text!("{all}.old_value"), Prec::Postfix);
                self.frame.values.insert(v, e);
            }
        }
        true
    }

    /// Reports an atomic instruction on one sample of a texture, for which only GLSL has a function.
    pub fn check_sampled_atomic(&mut self, t: &Texture, op: Atomic) {
        if t.multisample {
            self.lacks_atomic(op, "a sample of a texture");
        }
    }

    /// Atomic instructions in HLSL are functions, or methods of raw buffers, that write the old value into a variable.
    fn interlocked(&mut self, body: &Body<Target>, i: InstId, op: Atomic, args: &[Expr]) {
        let inst = &body.insts[i];
        let v = inst.results.at(0);
        let s = self.m.ty(body.values[v]).scalar().unwrap_or(Scalar::U32);
        let mut name = text!("Interlocked{}", atomic_name(op)[2]);
        let mut list: List<Text> = List::new();
        let mut object = None;
        let mut rest = 1;
        let bytes = body.args(i)[0]
            .as_value()
            .and_then(|v| self.frame.plan.defs[v])
            .filter(|&d| body.insts[d].op == Op::BytePtr);
        if let Some(d) = bytes {
            let [buffer, offset] = [body.args(d)[0], body.args(d)[1]];
            object = Some(self.val(buffer));
            let offset = self.val(offset);
            list.push(offset.text);
            if s.bits() == 64 {
                name.push_str("64");
            }
        } else if inst.op == Op::TexAtomic {
            list.push(args[0].index(&args[1].text).text);
            rest = 2;
        } else {
            list.push(args[0].text.clone());
        }
        let value = args.get(rest);
        match op {
            Atomic::Load => list.push(literal::scalar(self.lang, s, 0).text),
            Atomic::CompareExchange => {
                list.push(args[rest + 1].text.clone());
                list.extend(value.map(|v| v.text.clone()));
            }
            Atomic::Sub => {
                list.extend(value.map(|v| text!("-{}", v.primary())));
            }
            _ => list.extend(value.map(|v| v.text.clone())),
        }
        if s.is_float() {
            match op {
                // DXC has these functions for no other floats.
                Atomic::Exchange | Atomic::Store | Atomic::CompareExchange if s != Scalar::F32 => {
                    self.lacks_atomic(op, s.name());
                }
                Atomic::Exchange | Atomic::Store => {}
                Atomic::CompareExchange => name.push_str("FloatBitwise"),
                _ => self.lacks_atomic(op, s.name()),
            }
        }
        let needs_old = matches!(
            op,
            Atomic::Load | Atomic::Store | Atomic::Exchange | Atomic::CompareExchange
        );
        if needs_old || self.frame.plan.uses[v] > 0 {
            let old = self.declare_result(i);
            list.push(old);
        }
        let e = Expr::call(&name, &list);
        self.put(match object {
            Some(o) => text!("{}.{};", o.primary(), e.text),
            None => text!("{};", e.text),
        });
    }

    /// The address of an atomic place in MSL, where ordinary memory has to be named as atomic.
    pub fn atomic_place(&mut self, op: Atomic, place: &Expr, t: Type) -> Text {
        let Type::Ptr { to, space } = t else {
            return place.text.clone();
        };
        let s = self.m.ty(to).scalar().unwrap_or(Scalar::U32);
        let name = match s {
            Scalar::I32 => "atomic_int",
            Scalar::U32 => "atomic_uint",
            Scalar::F32 | Scalar::U64 if space == Space::Shared => {
                self.lacks_atomic(op, &text!("{} in 'groupshared' memory", s.name()));
                "atomic_uint"
            }
            Scalar::F32 => {
                let is_bits = matches!(op, Atomic::And | Atomic::Or | Atomic::Xor);
                if is_bits || matches!(op, Atomic::Min | Atomic::Max) {
                    self.lacks_atomic(op, s.name());
                }
                "atomic_float"
            }
            Scalar::U64 => "atomic_ulong",
            _ => {
                self.lacks_atomic(op, s.name());
                "atomic_uint"
            }
        };
        let space = match space {
            Space::Shared => "threadgroup",
            _ => "device",
        };
        if let Some(c) = &place.component {
            let n = Expr::new(c.index.0.clone(), c.index.1).at(Prec::Multiplicative);
            return text!("({name} {space}*)&{} + {n}", c.vector);
        }
        let a = self.address(place);
        text!("({name} {space}*){a}")
    }

    pub fn thread_op(&mut self, i: InstId, args: &[Expr], types: &[Type], t: Type) -> Expr {
        let body = self.body();
        let inst = &body.insts[i];
        match inst.op {
            Op::Barrier => self.barrier(Barrier::from_bits(inst.data)),
            Op::Wave => {
                let w = Wave::from_bits(inst.data);
                let second = types.get(1).copied().unwrap_or(Type::Void);
                if !crate::size_is_known(w, body.args(i), second) {
                    self.unsupported("clusters of a wave whose size is not a constant");
                }
                let lane = body.args(i).get(1);
                let known = lane.is_some_and(|l| l.as_const::<ConstId>().is_some());
                self.wave(Wave::from_bits(inst.data), args, known, types, t)
            }
            _ => {
                let is_used = inst.results.iter().any(|v| self.frame.plan.uses[v] > 0);
                self.atomic(inst.data, args, types, t, is_used)
            }
        }
    }

    fn atomic(&mut self, data: u32, args: &[Expr], types: &[Type], t: Type, is_used: bool) -> Expr {
        let op = Atomic::from_bits(data);
        let lang = self.lang;
        let s = t.scalar().unwrap_or(Scalar::U32);
        let names = atomic_name(op);
        match lang {
            Lang::Metal => {
                let mut list = List::from([self.atomic_place(op, &args[0], types[0])]);
                list.extend(args.get(1).map(|v| v.text.clone()));
                list.push(RELAXED.into());
                let name = match op {
                    // Metal has only these two for 64 bits, and they give nothing.
                    Atomic::Min if s == Scalar::U64 && !is_used => "min",
                    Atomic::Max if s == Scalar::U64 && !is_used => "max",
                    _ if s == Scalar::U64 => {
                        let what = match op {
                            Atomic::Min | Atomic::Max => "ulong that gives the old value",
                            _ => "ulong",
                        };
                        self.lacks_atomic(op, what);
                        names[0]
                    }
                    _ => names[0],
                };
                if s == Scalar::U64 {
                    self.need_version((2, 4), "atomic instructions on ulong");
                }
                Expr::call(&text!("atomic_{name}_explicit"), &list)
            }
            Lang::Wgsl => {
                if s.is_float() {
                    self.lacks_atomic(op, s.name());
                }
                let mut list = List::from([self.address(&args[0])]);
                list.extend(args.get(1).map(|v| v.arg(lang)));
                Expr::call(&text!("atomic{}", names[1]), &list)
            }
            _ => {
                if s.is_float() {
                    self.extension("GL_EXT_shader_atomic_float");
                    if op == Atomic::CompareExchange {
                        self.unsupported("compareExchange on floats in glsl");
                    }
                    if matches!(op, Atomic::Min | Atomic::Max) || s == Scalar::F16 {
                        self.extension("GL_EXT_shader_atomic_float2");
                    }
                    if let Type::Vector(..) = t {
                        self.extension("GL_NV_shader_atomic_fp16_vector");
                    }
                }
                if s.bits() == 64 && s.is_int() {
                    self.extension("GL_EXT_shader_atomic_int64");
                }
                let mut list = List::from([args[0].text.clone()]);
                let mut f = names[3];
                match (op, args.get(1)) {
                    (Atomic::Load, _) => {
                        // Changing nothing gives the old value, without an extension for loads.
                        list.push(if s.is_float() {
                            f = "Add";
                            // The sum of the two different zeros is the positive one, so that one would change memory.
                            literal::float(lang, s, -0.0).text
                        } else {
                            literal::scalar(lang, s, 0).text
                        });
                    }
                    (Atomic::CompareExchange, Some(v)) => {
                        list.push(args[2].text.clone());
                        list.push(v.text.clone());
                    }
                    (Atomic::Sub, Some(v)) => list.push(text!("-{}", v.primary())),
                    (_, v) => list.extend(v.map(|v| v.text.clone())),
                }
                Expr::call(&text!("atomic{f}"), &list)
            }
        }
    }

    fn barrier(&mut self, b: Barrier) -> Expr {
        let memory = b.shared || b.buffers || b.images;
        // The threads of a wave run together in Direct3D, so there they never have to wait for each other.
        let waits = b.sync && !(b.wave && self.lang == Lang::Hlsl);
        if !waits && !memory {
            return Expr::atom("");
        }
        match self.lang {
            Lang::Metal => {
                let mut flags = Text::new();
                for (wanted, name) in [
                    (b.buffers, "mem_device"),
                    (b.shared, "mem_threadgroup"),
                    (b.images, "mem_texture"),
                    (!memory, "mem_none"),
                ] {
                    if wanted {
                        flags.push_str(if flags.is_empty() { "" } else { " | " });
                        flags.push_str(&text!("mem_flags::{name}"));
                    }
                }
                let who = if b.wave { "simdgroup" } else { "threadgroup" };
                if !b.sync && self.platform.allows((3, 2)) {
                    let who = if b.device && !b.wave { "device" } else { who };
                    return Expr::atom(text!(
                        "atomic_thread_fence({flags}, memory_order_seq_cst, thread_scope_{who})"
                    ));
                }
                // Before that only a barrier that waits exists, which is wrong where some threads do not arrive.
                Expr::atom(text!("{who}_barrier({flags})"))
            }
            Lang::Wgsl if b.wave => {
                self.unsupported("a barrier for the threads of a wave in wgsl");
                Expr::atom("")
            }
            Lang::Wgsl => {
                let mut calls: List<&str> = List::new();
                if b.buffers {
                    calls.push("storageBarrier()");
                }
                if b.images {
                    calls.push("textureBarrier()");
                }
                if b.shared || calls.is_empty() {
                    calls.push("workgroupBarrier()");
                }
                let last = calls.pop().unwrap_or("workgroupBarrier()");
                for c in calls.iter() {
                    self.put(text!("{c};"));
                }
                Expr::atom(last)
            }
            Lang::Hlsl => {
                let what = match (b.shared, b.buffers || b.images) {
                    (true, true) => "All",
                    (false, true) => "Device",
                    _ => "Group",
                };
                let sync = match waits {
                    true => "WithGroupSync",
                    false => "",
                };
                Expr::atom(text!("{what}MemoryBarrier{sync}()"))
            }
            _ => {
                if b.wave {
                    self.extension("GL_KHR_shader_subgroup_basic");
                    return Expr::atom("subgroupBarrier()");
                }
                if !memory {
                    return Expr::atom("barrier()");
                }
                self.extension("GL_KHR_memory_scope_semantics");
                let mut kinds = Text::new();
                for (wanted, name) in [
                    (b.shared, "gl_StorageSemanticsShared"),
                    (b.images, "gl_StorageSemanticsImage"),
                    (b.buffers, "gl_StorageSemanticsBuffer"),
                ] {
                    if wanted {
                        kinds.push_str(if kinds.is_empty() { "" } else { " | " });
                        kinds.push_str(name);
                    }
                }
                let scope = if b.device {
                    "gl_ScopeDevice"
                } else {
                    "gl_ScopeWorkgroup"
                };
                let order = "gl_SemanticsAcquireRelease";
                Expr::atom(if b.sync {
                    text!("controlBarrier(gl_ScopeWorkgroup, {scope}, {kinds}, {order})")
                } else {
                    text!("memoryBarrier({scope}, {kinds}, {order})")
                })
            }
        }
    }

    /// `known_lane` tells whether the lane to read from is a constant.
    fn wave(&mut self, w: Wave, args: &[Expr], known_lane: bool, types: &[Type], t: Type) -> Expr {
        let lang = self.lang;
        match w {
            Wave::LaneCount => return self.system_value(System::WaveLaneCount, t),
            Wave::LaneIndex => return self.system_value(System::WaveLaneIndex, t),
            _ => {}
        }
        if lang == Lang::Wgsl {
            self.head("enable subgroups;");
        }
        let mut texts: List<Text> = args.iter().map(|a| a.arg(lang)).collect();
        if let (Lang::Wgsl, Some(lane), Some(&ty)) = (lang, args.get(1), types.get(1)) {
            // By the specification any integer names a lane, but some compilers take only `u32`.
            texts[1] = self.cast(lane, ty, Type::Scalar(Scalar::U32)).text;
        }
        let slot = match lang {
            Lang::Metal => 0,
            Lang::Wgsl => 1,
            Lang::Hlsl => 2,
            _ => 3,
        };
        let Some((_, names, extension)) = WAVES.iter().find(|(x, ..)| *x == w) else {
            self.lacks_operation(w.name());
            return Expr::atom("0");
        };
        let partly = match types.get(1) {
            _ if w.combination().is_none() && w != Wave::PrefixCountTrue => None,
            Some(Type::Vector(..)) => Some(Partly::Set),
            Some(_) => Some(Partly::Clusters),
            None => None,
        };
        let extension = match (partly, w) {
            (Some(Partly::Clusters), _) => "clustered",
            (Some(Partly::Set), _) => "",
            _ => extension,
        };
        if lang == Lang::Glsl && (w == Wave::Match || partly == Some(Partly::Set)) {
            self.extension("GL_NV_shader_subgroup_partitioned");
        }
        if lang == Lang::Glsl && !extension.is_empty() {
            self.extension(&text!("GL_KHR_shader_subgroup_{extension}"));
        }
        if lang == Lang::Glsl && (!extension.is_empty() || w == Wave::Match || partly.is_some()) {
            let small = match types.first().and_then(|t| t.scalar()) {
                Some(Scalar::I8 | Scalar::U8) => "int8",
                Some(Scalar::I16 | Scalar::U16) => "int16",
                Some(Scalar::I64 | Scalar::U64) => "int64",
                Some(Scalar::F16) => "float16",
                _ => "",
            };
            if !small.is_empty() {
                self.extension(&text!("GL_EXT_shader_subgroup_extended_types_{small}"));
            }
        }
        if lang == Lang::Metal && types.first().is_some_and(|t| is_long(*t)) {
            let message = text!(
                "metal has no wave operation '{}' on integers of 64 bits",
                w.name()
            );
            let help = "use numbers of 32 bits, or give metal other code with '__target_switch'";
            self.lacks(55204, message, help.into());
            return Expr::atom("0");
        }
        if let Some(partly) = partly {
            let Some(f) = partly_name(lang, w, names[slot], partly) else {
                self.unsupported(format_args!(
                    "the wave operation `{}` on some of the threads in {}",
                    w.name(),
                    lang.name()
                ));
                return Expr::atom("0");
            };
            return Expr::call(&f, &texts);
        }
        let boolean = matches!(types.first(), Some(Type::Scalar(Scalar::Bool)));
        match (lang, w) {
            // A sum of ones counts.
            (Lang::Metal, Wave::CountTrue) => {
                return Expr::atom(text!("simd_sum(uint({}))", texts[0]));
            }
            (Lang::Metal, Wave::PrefixCountTrue) => {
                return Expr::atom(text!("simd_prefix_exclusive_sum(uint({}))", texts[0]));
            }
            (Lang::Wgsl, Wave::CountTrue) => {
                return Expr::atom(text!("subgroupAdd(u32({}))", texts[0]));
            }
            (Lang::Wgsl, Wave::PrefixCountTrue) => {
                return Expr::atom(text!("subgroupExclusiveAdd(u32({}))", texts[0]));
            }
            (Lang::Glsl, Wave::CountTrue) => {
                return Expr::atom(text!(
                    "subgroupBallotBitCount(subgroupBallot({}))",
                    texts[0]
                ));
            }
            (Lang::Glsl, Wave::PrefixCountTrue) => {
                return Expr::atom(text!(
                    "subgroupBallotExclusiveBitCount(subgroupBallot({}))",
                    texts[0]
                ));
            }
            (Lang::Metal, Wave::Ballot) => {
                let f = self.helper("wave_ballot", |name| {
                    text!(
                        "uint4 {name}(bool value)\n{{\n    \
                         ulong bits = ulong(simd_vote::vote_t(simd_active_threads_mask()) & simd_vote::vote_t(simd_ballot(value)));\n    \
                         return uint4(uint(bits), uint(bits >> 32), 0U, 0U);\n}}\n"
                    )
                });
                return Expr::call(&f, &texts);
            }
            (Lang::Metal, Wave::QuadReadX | Wave::QuadReadY | Wave::QuadReadDiagonal) => {
                // The lowest bit of the number of a thread in its quad says left or right, the next one up or down.
                let bit = match w {
                    Wave::QuadReadX => 1,
                    Wave::QuadReadY => 2,
                    _ => 3,
                };
                let lane = self.system_value(System::QuadLaneIndex, Type::Scalar(Scalar::U32));
                return Expr::atom(text!(
                    "quad_shuffle({}, ushort({} ^ {bit}U))",
                    texts[0],
                    lane.primary()
                ));
            }
            (Lang::Glsl, Wave::Rotate) if texts.len() > 2 => {
                return Expr::call("subgroupClusteredRotate", &texts);
            }
            (Lang::Metal, Wave::Rotate) if texts.len() > 2 => {
                self.unsupported("rotating within clusters of a wave in metal");
                return args[0].clone();
            }
            (Lang::Metal, Wave::Rotate) => {
                return Expr::atom(text!("{}({}, ushort({}))", names[0], texts[0], texts[1]));
            }
            (Lang::Metal, Wave::ReadLane | Wave::Shuffle | Wave::QuadReadLane) => {
                let f = names[0];
                return Expr::atom(text!("{f}({}, ushort({}))", texts[0], texts[1]));
            }
            (Lang::Wgsl, Wave::QuadReadLane) => {
                // The number of the lane has to be a constant there.
                if known_lane {
                    return Expr::call("quadBroadcast", &texts);
                }
                self.unsupported("reading from a lane of a quad that is not a constant in wgsl");
                return args[0].clone();
            }
            (Lang::Glsl, Wave::QuadAny | Wave::QuadAll) => {
                self.extension("GL_KHR_shader_subgroup_vote");
                self.extension("GL_EXT_shader_quad_control");
                let f = if w == Wave::QuadAny { "Any" } else { "All" };
                return Expr::call(&text!("subgroupQuad{f}"), &texts);
            }
            (Lang::Wgsl, Wave::QuadAny | Wave::QuadAll) => {
                let x = &texts[0];
                // The own lane, then the others. An operator that stops early would leave some lanes without an answer.
                let [a, b, c] =
                    ["X", "Y", "Diagonal"].map(|way| text!("(quadSwap{way}(u32({x})) != u32(0))"));
                let f = if w == Wave::QuadAny { "any" } else { "all" };
                return Expr::atom(text!("{f}(vec4<bool>({x}, {a}, {b}, {c}))"));
            }
            (Lang::Metal, Wave::AllEqual) => {
                // All values are the same when the smallest one is the largest.
                let e = text!("simd_min({}) == simd_max({})", texts[0], texts[0]);
                let vector = matches!(types[0], Type::Vector(..));
                return if boolean {
                    Expr::new(
                        text!("simd_all({}) || !simd_any({})", texts[0], texts[0]),
                        Prec::Or,
                    )
                } else if vector {
                    Expr::atom(text!("all({e})"))
                } else {
                    Expr::new(e, Prec::Equality)
                };
            }
            // It answers for each component.
            (Lang::Hlsl, Wave::AllEqual) if matches!(types[0], Type::Vector(..)) => {
                let each = Expr::call(names[slot], &texts);
                return Expr::call("all", &[each.text]);
            }
            (Lang::Wgsl, Wave::AllEqual) => {
                let e = text!("subgroupMin({}) == subgroupMax({})", texts[0], texts[0]);
                let vector = matches!(types[0], Type::Vector(..));
                return if boolean {
                    Expr::new(
                        text!("subgroupAll({}) || !subgroupAny({})", texts[0], texts[0]),
                        Prec::Or,
                    )
                } else if vector {
                    Expr::atom(text!("all({e})"))
                } else {
                    Expr::new(e, Prec::Equality)
                };
            }
            _ => {}
        }
        let f = names[slot];
        if f.is_empty() {
            self.lacks_operation(w.name());
            return args.first().cloned().unwrap_or(Expr::atom("0"));
        }
        if lang == Lang::Wgsl && matches!(w, Wave::And | Wave::Or | Wave::Xor) && boolean {
            self.unsupported("bit operations on bool over a wave in wgsl");
        }
        Expr::call(f, &texts)
    }

    /// Whether the text of an atomic or wave instruction contains an operand more than once.
    pub fn threads_repeat(&self, body: &Body<Target>, i: InstId, k: usize) -> bool {
        let inst = &body.insts[i];
        let apart = matches!(self.lang, Lang::Metal | Lang::Wgsl);
        match inst.op {
            Op::Atomic => apart && k > 0 && Atomic::from_bits(inst.data) == Atomic::CompareExchange,
            Op::Wave => match Wave::from_bits(inst.data) {
                Wave::AllEqual => apart,
                Wave::QuadAny | Wave::QuadAll => self.lang == Lang::Wgsl,
                _ => false,
            },
            _ => false,
        }
    }

    /// A value that the hardware defines, in a function that gets it from its caller or reads it itself.
    pub fn system_value(&mut self, s: System, t: Type) -> Expr {
        let e = match self.frame.hidden.get(&Hidden::System(s)) {
            Some(e) => e.clone(),
            None => match self.lang {
                Lang::Glsl => self.system_glsl(s),
                Lang::Hlsl if s == System::WaveLaneCount => Expr::atom("WaveGetLaneCount()"),
                Lang::Hlsl if s == System::WaveLaneIndex => Expr::atom("WaveGetLaneIndex()"),
                _ => self.hidden_param(Hidden::System(s)).1,
            },
        };
        let native = match e.stored.native {
            Some(s) => super::ops::with_scalar(t, s),
            None => self.system_type(s),
        };
        let e = e.stored(Stored::default());
        if native == t {
            e
        } else {
            self.cast(&e, native, t)
        }
    }
}
