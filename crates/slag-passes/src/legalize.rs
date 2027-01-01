//! The passes in their order.

use crate::{
    abilities, alike, arrivals, asm, atomics, attributes, borders, calls, clean, coherence,
    compact, constants, counters, descriptors, elements, entry, exchange, immediate, inside,
    integers, interlock, kept, late, late_writes, lists, literals, lone, matrices, matrix_places,
    memory, narrow, neighbours, nodes, objects, once, ops, orders, outside, pairs, partial,
    payload, pieces, pointers, precise, printed, rays, resources, sampling, screen, searched,
    shown, split, statics, strings, structure, subpass, tables, taken, texels, tidy, unread,
    unroll, unwritten, values, versions, waves,
};
use slag_base::{Code, Diag, Diags, List, Names, Set, Severity, Sources, Span, Table, text};
use slag_ir::*;
use slag_layout::Layouts;

/// How deep types may contain each other. Passes and emitters follow them by recursion.
///
/// The program can have 128 levels, and the buffers around them and what the passes add are some more.
const NESTED: u32 = 136;
/// The members that a type may have, counted with those of its members. Arrays count as one element.
/// Passes look at each of them, and structs that contain the same struct twice double the number at each level.
const MEMBERS: u32 = 1 << 16;
/// How deep statements may contain each other at the end. Emitters follow them by recursion and use more stack for each than passes do.
const DEPTH: usize = 180;

/// The calls that stay in the program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Calls {
    /// Those that change something, or give a result that is used.
    Needed,
    /// All, so that a debugger can step into every function.
    All,
}

/// What the host wants of the program, whatever the target can express.
#[derive(Clone)]
pub struct Wishes<'a> {
    pub calls: Calls,
    /// Parameters of the program stay when nothing uses them.
    pub keeps_params: bool,
    /// The stages before the fragment shader give the position with the other sign in `y`. Only Vulkan and OpenGL need it.
    pub turns_y: bool,
    /// The fragment shader gets `w` of the position as Direct3D gives it, and not `1/w`. Only Vulkan and OpenGL need it.
    pub inverts_w: bool,
    /// The program tells which values the variables of the source have, for a debugger.
    pub shows_variables: bool,
    /// Notes say what reverse derivatives keep. They need the text of the program.
    pub reports_kept: Option<&'a Sources>,
    /// The compiler after this one may not fuse or reorder any arithmetic.
    pub is_exact: bool,
    /// The program tells what the source calls the types of its parameters. Only SPIR-V has a place for them.
    pub tells_types: bool,
    /// The program has other names than the source, except for entry points and semantics.
    pub hides_names: bool,
}

impl Wishes<'_> {
    /// What nobody asked to be different.
    pub const NONE: Wishes<'static> = Wishes {
        calls: Calls::Needed,
        keeps_params: false,
        turns_y: false,
        inverts_w: false,
        shows_variables: false,
        reports_kept: None,
        is_exact: false,
        tells_types: false,
        hides_names: false,
    };
}

/// Gives the part that a struct inherits a name that every target can write.
///
/// The reflection has been made before, and hosts find the part there by its own name, which no field of a program can have.
fn name_bases(m: &mut Module<Mono>, names: &mut Names) {
    let (inherited, name) = (names.add("$base"), names.add("base"));
    for (_, s) in m.structs.iter_mut() {
        for f in s.fields.iter_mut().filter(|f| f.name == inherited) {
            f.name = name;
        }
    }
}

/// Turns a checked and expanded program into what the target can express, as [`slag_ir::target`] promises it to emitters.
///
/// The layouts are those of this module, from [`slag_layout::assign_with`].
/// Gives `None` when the target cannot express the program. The diagnostics then say what and where, unless there was no room for it.
pub(crate) fn legalize(
    mut m: Module<Mono>,
    layouts: &Layouts,
    platform: &Platform,
    wishes: &Wishes,
    room: &mut Room,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<Module<Target>> {
    if platform.lang == Lang::Interp {
        // It runs the program as it is before these steps, so nothing could take what they would make.
        let help = "ask for a program that the interpreter runs, which is another kind of target";
        let what = "the interpreter as a target for code";
        diags.push(Diag::unsupported(Span::NONE, what, help));
        return None;
    }
    let clean_all = |m: &mut Module<Mono>, order: &[FuncId]| clean_all(m, order, wishes.calls);
    let before = diags.errors();
    check_types(&m, diags)?;
    let shown = wishes.shows_variables.then_some(platform);
    shown::settle(&mut m, shown);
    assert_valid(&m, names, "settling what a debugger is shown");
    late::check(&m, platform, names, diags)?;
    check_threads(&m, platform, diags);
    // The steps from the texel that is read to the one that is written are still as the source has them.
    partial::settle(&mut m, platform);
    assert_valid(&m, names, "writing parts of texels");
    name_bases(&mut m, names);
    taken::take(&mut m, platform, names, diags)?;
    assert_valid(&m, names, "taking resources");
    exchange::settle(&mut m, platform, shown, room, names, diags)?;
    precise::mark(&mut m, platform, diags);
    objects::settle(&mut m, room, names, diags)?;
    rays::legalize_stages(&mut m, platform, names, diags)?;
    if platform.lang == Lang::Spirv {
        crate::carriers::give_carriers(&mut m, names);
    }
    pieces::inline_users(&mut m, room, names, diags)?;
    payload::fill_payloads(&mut m, platform.lang, names, diags)?;
    if platform.lang.is_khronos() {
        payload::move_payloads(&mut m);
    } else if platform.lang.is_d3d() {
        payload::wrap_payloads(&mut m, names);
    }
    entry::legalize_entries(&mut m, platform, names, diags, layouts)?;
    let order = calls::callees_first(&m, names, diags)?;
    let report = |m: &Module<Mono>, names: &Names, diags: &mut Diags| {
        if let Some(sources) = wishes.reports_kept {
            kept::report(m, names, sources, diags);
        }
    };
    crate::untyped::settle(&mut m, platform.lang, diags);
    let has_no_pairs = !matches!(platform.lang, Lang::Spirv | Lang::Glsl);
    if has_no_pairs {
        pairs::separate(&mut m, platform.lang, names);
    }
    // Until here a call can pass on the address of something that is not in the memory of the parameter, such as a payload.
    calls::copy_arguments(&mut m);
    assert_valid(&m, names, "copying arguments");
    // No function gets the address of a position now, so each access says what it is.
    screen::change_positions(&mut m, platform, wishes);
    // Small bodies first, because they are copied for each call.
    clean_all(&mut m, &order);
    asm::refuse(&m, &order, platform, names, diags);
    asm::statics::refuse(&mut m, &order, names, diags);
    resources::check_calls(&m, &order, diags);
    if diags.errors() != before {
        return None;
    }
    let users = statics::users(&mut m, &order);
    let has_places = pointers::are_needed(&m);
    let knowing = literals::users(&m, &order);
    let computing = attributes::users(&m, &order);
    let ordering = interlock::users(&m, &order);
    let waiting = abilities::users(&m, &order);
    // No other function can name what an exported one takes.
    let has_made = asm::makes_resources(&m, &order) || !m.taken().is_empty();
    let has_nodes = nodes::are_there(&m);
    let needs_copy = |m: &Module<Mono>, f: FuncId| {
        resources::needs_inlining(m, f, has_made)
            || strings::has_text(m, f)
            || has_nodes && nodes::is_passed(m, f)
            || users[f]
            || has_places && pointers::wants_inlining(m, f)
            || calls::gives_place(m, f)
            || knowing[f]
            || computing[f]
            || ordering[f]
            || waiting[f]
    };
    calls::refuse_callbacks(&m, &order, diags, needs_copy);
    if diags.errors() != before {
        return None;
    }
    // An index that is wrong before functions are put in place is wrong for every call.
    if unroll::unroll_known(&mut m, &order, room) {
        clean_all(&mut m, &order);
    }
    // Where nobody needs what a function gives, the call is gone.
    let order = calls::callees_first(&m, names, diags)?;
    outside::report(&mut m, &order, names, diags);
    if diags.errors() != before {
        return None;
    }
    // Where a function stands in the place of its calls, nobody can tell any more what is kept for it.
    report(&m, names, diags);
    // A debugger shows whole values and steps into every function.
    let is_free = wishes.calls == Calls::Needed;
    let receivers = match platform.lang {
        Lang::Hlsl => borders::receivers(&m),
        _ => Set::new(),
    };
    let sharing = match platform.lang {
        Lang::Wgsl | Lang::Hlsl | Lang::Glsl => calls::sharing(&m, &order),
        _ => Set::new(),
    };
    let leaving = match platform.is_old_hlsl() {
        true => outside::given(&mut m, &order),
        false => Set::new(),
    };
    let reading = narrow::readers(&m, &order);
    calls::inline(&mut m, &order, room, diags, |m, f| {
        // A program in DXIL is one function.
        platform.lang == Lang::Dxil
            || calls::takes_place(&m.funcs[f])
            || is_free && reading[f]
            || receivers.contains(&f)
            || sharing.contains(&f)
            || leaving.contains(&f)
            || platform.lang == Lang::Glsl && lists::is_changed_by(m, f)
            || needs_copy(m, f)
    })?;
    let order = calls::callees_first(&m, names, diags)?;
    assert_valid(&m, names, "putting functions in the place of their calls");
    tables::fix_statics(&mut m);
    statics::make_local(&mut m, &order, shown);
    clean_all(&mut m, &order);
    assert_valid(&m, names, "cleaning");
    if is_free && narrow::narrow_all(&mut m, &order) {
        clean_all(&mut m, &order);
    }
    // Everything after this may ask for constants, and in the rounds that are written out there are more of them.
    if unroll::unroll(&mut m, &order, room, diags)? {
        clean_all(&mut m, &order);
    }
    let has_wrong = outside::leave_out(&mut m, &order, names, diags);
    if outside::name_only_elements(&mut m, &order) || has_wrong {
        clean_all(&mut m, &order);
    }
    attributes::name_inputs(&mut m, &order, platform, diags)?;
    if has_places {
        pointers::follow(&mut m, &order, platform.lang == Lang::Metal, diags);
        if diags.errors() != before {
            return None;
        }
        clean_all(&mut m, &order);
    }
    // A pointer may still lead to a parameter before this, which is no memory that holds numbers.
    crate::numbered::refuse(&m, &order, platform.lang, diags);
    if platform.lang == Lang::Metal {
        crate::numbered::read_from_memory(&mut m, &order, diags);
    }
    if diags.errors() != before {
        return None;
    }
    // By now the branches for other stages are gone, and what they ask for with them.
    abilities::settle(&mut m, &order, platform, diags);
    entry::settle_absent(&mut m, platform, diags);
    arrivals::check(&mut m, &order, platform, diags);
    neighbours::ask(&mut m, &order, platform, diags);
    strings::hash_texts(&mut m, &order, names, diags)?;
    printed::settle(&mut m, &order, platform.lang, names, diags)?;
    orders::settle(&mut m, &order, platform, diags)?;
    atomics::check(&m, order.iter().copied(), platform, diags)?;
    sampling::check(&mut m, &order, platform, diags);
    if platform.lang.is_khronos() {
        waves::check(&m, &order, diags);
    }
    let sound = diags.errors();
    matrices::check(&m, &order, platform, diags);
    if platform.lang.is_d3d() {
        matrix_places::check(&mut m, &order, diags);
    }
    if diags.errors() != sound {
        return None;
    }
    if platform.lang.is_d3d() {
        matrix_places::count_numbers(&mut m, &order);
    }

    let set = layouts.bindless_set;
    descriptors::declare_heaps(&mut m, &order, platform, set, names, diags)?;
    clean_all(&mut m, &order);
    assert_valid(&m, names, "declaring the heaps");

    elements::check_pointers(&m, &order, diags);
    if diags.errors() != sound {
        return None;
    }
    let declared = m.globals.len();
    let shrunk = resources::split_resources(&mut m, platform, room, names, diags, layouts)?;
    // Each resource has a new global now, and nothing names those of the source any more.
    for (_, g) in m.globals.iter_mut().skip(declared) {
        g.is_kept = wishes.keeps_params && g.kind == GlobalKind::Param;
    }
    subpass::make_inputs(&mut m, platform, names, diags);
    // Splitting has left out what nobody calls.
    let order: List<FuncId> = m.funcs.ids().collect();
    clean_all(&mut m, &order);
    assert_valid(&m, names, "splitting resources");
    if platform.lang != Lang::Metal {
        pointers::check_unset(&m, &order, names, diags);
        if diags.errors() != sound {
            return None;
        }
    }
    if has_no_pairs {
        pairs::choose_samplers(&mut m, &shrunk);
        pairs::check(&m, &shrunk, platform.lang, diags);
    }
    if platform.lang == Lang::Dxil {
        statics::make_all_local(&mut m, shown);
        assert_valid(&m, names, "making variables local");
    }
    memory::legalize_memory(&mut m, platform, layouts, &shrunk, room, names, diags)?;
    counters::declare(&mut m, platform, names);
    if platform.lang == Lang::Wgsl {
        immediate::settle(&mut m, names, diags);
    }
    assert_valid(&m, names, "the memory");
    values::legalize_types(&mut m, platform);
    assert_valid(&m, names, "the types");
    // Some instructions are a problem only with certain constants, so these have to be known.
    clean_all(&mut m, &order);
    interlock::keep_order(&mut m, platform);
    interlock::warn_exported(&m, platform, names, diags);
    ops::legalize_ops(&mut m, platform);
    waves::settle(&mut m, platform);
    tables::follow_constants(&mut m, names);
    clean_all(&mut m, &order);
    assert_valid(&m, names, "the instructions");
    integers::settle(&mut m, platform);
    assert_valid(&m, names, "the integers");
    tables::split_tables(&mut m, platform, names, diags)?;
    once::compute_once(&mut m);
    searched::index_memory(&mut m, platform, names);
    assert_valid(&m, names, "computing once");
    coherence::mark(&mut m, platform, diags);
    unread::settle(&mut m, &order, names, diags);
    if platform.lang == Lang::Hlsl {
        borders::settle(&mut m, room, diags)?;
        lone::unwrap_arrays(&mut m);
        assert_valid(&m, names, "the borders");
    }
    inside::settle(&mut m, platform);
    assert_valid(&m, names, "what lies inside of lists and structs");
    if platform.is_old_hlsl() {
        unwritten::settle(&mut m);
        late_writes::settle(&mut m);
        assert_valid(&m, names, "writing to places that only the shader knows");
    }
    if platform.lang.is_d3d() || platform.lang == Lang::Metal {
        precise::mark_outputs(&mut m, platform.lang);
    }

    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        structure::structure(&mut f.body, &mut t, platform.jumps());
        tidy::tidy(&mut f.body, &mut t, true);
    }
    lists::wrap(&mut m, platform, names);
    assert_valid(&m, names, "the lists");
    alike::settle(&mut m, platform, names);
    assert_valid(&m, names, "the loops that are the same for all threads");
    constants::hide_constants(&mut m, platform);
    statics::store_addresses(&mut m, &order, platform);
    calls::copy_counters(&mut m, platform);
    for (_, f) in m.funcs.iter() {
        if f.body.depth() > DEPTH {
            diags.push(calls::too_deep(f.span));
        }
    }
    let order = calls::callees_first(&m, names, diags)?;
    texels::settle(&mut m, &order, platform, diags);
    if platform.lang.is_khronos() {
        keep_one_block(&mut m, &order);
    }
    for (_, g) in m.globals.iter_mut() {
        // Buffers without any data have lost their places, because no target can declare them.
        g.is_kept &= !g.bindings.is_empty();
    }
    taken::settle_types(&mut m);
    let m: Module<Target> = compact::compact(&m, &order);
    values::missing_types(&m, platform, diags);
    versions::check(&m, platform, names, diags);
    check_defaults(&m, platform, names, diags);
    nodes::check(&m, platform, names, diags);
    let is_new = diags.errors() == before;
    let taken = m.taken();
    for (id, g) in m.globals.iter() {
        // Layout has said why when it gives no number, but its caller may have gone on.
        let has_none = g.kind == GlobalKind::Param && g.bindings.is_empty();
        if is_new && has_none && !taken.contains(&id) {
            let what = text!("the parameter '{}' without a binding", names.get(g.name));
            diags.push(Diag::unsupported(
                g.span,
                what,
                "give it a place with ':register(...)' or '[[vk::binding(...)]]'",
            ));
        }
    }
    if diags.errors() == before {
        check_result(&m, platform, names, diags);
    }
    (diags.errors() == before).then_some(m)
}

/// Lets go of push constants that nothing uses if there are others.
///
/// A shader of Vulkan has at most one block of them, so a second one would make it invalid for nothing.
fn keep_one_block(m: &mut Module<Mono>, order: &[FuncId]) {
    let is_block = |g: &Global| (g.bindings.iter()).any(|b| b.class == BindClass::PushConstant);
    let (t, funcs) = split(m);
    let mut has_one = order.iter().any(|&f| {
        let b = &funcs[f].body;
        let mut args = b.order.as_slice().iter().flat_map(|&i| b.args(i));
        args.any(|&a| statics::global_of(&t, a).is_some_and(|g| is_block(&t.globals[g])))
    });
    for (_, g) in m.globals.iter_mut() {
        if g.is_kept && is_block(g) {
            // One that is used stays without this.
            g.is_kept = !has_one;
            has_one = true;
        }
    }
}

/// Reports numbers of threads that the host decides later, for targets where they are fixed.
fn check_threads(m: &Module<Mono>, platform: &Platform, diags: &mut Diags) {
    let counts = m.entries.iter().flat_map(|(_, e)| e.threads);
    for t in counts.filter(|_| platform.lang.is_d3d()) {
        if let Count::Constant(_, span) = t {
            let what = "the target has no specialization constants, so they cannot decide the number of threads in a group";
            let d = Diag::error(55205, span, what);
            diags.push(d.help(
                "write a number, and compile the shader once for each number that is needed",
            ));
        }
    }
}

/// Reports specialization constants whose default value the target cannot store.
fn check_defaults(m: &Module<Target>, platform: &Platform, names: &Names, diags: &mut Diags) {
    let calculated = |g: &&Global| {
        let init = g.init.map(|c| m.consts.get(c));
        matches!(g.kind, GlobalKind::Specialization(_)) && matches!(init, Some(Const::Calc { .. }))
    };
    let globals = m.globals.iter().map(|(_, g)| g).filter(calculated);
    for g in globals.filter(|_| platform.lang.is_khronos()) {
        let name = names.get(g.name);
        let what = text!(
            "the default value of '{name}' depends on another specialization constant, but the target stores it as a number"
        );
        diags.push(Diag::error(57008, g.span, what).help(
            "write the number, or make it a 'static const', which has the value that follows from the others",
        ));
    }
}

/// Stops a mistake of the passes here, because an emitter would turn it into wrong output.
fn check_result(m: &Module<Target>, platform: &Platform, names: &Names, diags: &mut Diags) {
    slag_ir::check(m, names, "the passes", diags);
    let problems = verify_target(m, platform, names);
    let Some(first) = problems.first() else {
        return;
    };
    let span = m
        .entries
        .iter()
        .next()
        .map_or(Span::default(), |(_, e)| m.funcs[e.func].span);
    diags.push(Diag::new(
        Severity::Error,
        Code::INTERNAL,
        span,
        text!("the passes made something that the target cannot express: {first}"),
    ));
}

/// Drops the instructions that nobody needs, and gives the functions that are still called.
///
/// A program that runs on the CPU may have functions that reach themselves. Such a program stays as it is.
pub fn drop_unused(m: &mut Module<Mono>, names: &Names) -> List<FuncId> {
    shown::settle(m, None);
    let mut circles = Diags::new();
    let Some(order) = calls::callees_first(m, names, &mut circles) else {
        return m.funcs.ids().collect();
    };
    clean_all(m, &order, Calls::Needed);
    calls::callees_first(m, names, &mut circles).unwrap_or(order)
}

pub(crate) fn clean_all(m: &mut Module<Mono>, order: &[FuncId], calls: Calls) {
    let (mut t, funcs) = split(m);
    for &f in order {
        clean(&mut funcs[f].body, &mut t);
        // The callers come later, and drop the calls whose results they do not need.
        if calls == Calls::Needed && tidy::is_idle::<Mono, _>(&funcs[f].body, &t) {
            t.idle.insert(f);
        }
    }
}

/// Reports types that contain others too often or too many of them.
fn check_types(m: &Module<Mono>, diags: &mut Diags) -> Option<()> {
    // The depth of each struct, from the structs in its fields. A pointer ends the way, so there are no circles.
    // The second number counts the members.
    let mut depth: Table<TypeId, (u32, u32)> = Table::new();
    depth.resize(m.types.len(), (0, 1));
    for _ in 0..=NESTED {
        let mut changed = false;
        for (id, t) in m.types.iter() {
            let inner = match t {
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. }
                | Type::ConstantBuffer { elem, .. }
                | Type::ParameterBlock { elem, .. }
                | Type::StructuredBuffer { elem, .. } => depth[elem],
                Type::Struct(s) => {
                    let fields = m.structs[s].fields.iter();
                    fields.fold((0, 1), |(deep, all), f| {
                        let (d, n) = depth[f.ty];
                        (deep.max(d), u32::saturating_add(all, n))
                    })
                }
                _ => continue,
            };
            let new = (inner.0 + 1, inner.1);
            changed |= depth[id] != new;
            depth[id] = new;
        }
        let too_much = |(_, d): &(TypeId, &(u32, u32))| d.0 > NESTED || d.1 > MEMBERS;
        if let Some((id, d)) = depth.iter().find(too_much) {
            let span = match m.types.get(id) {
                Type::Struct(s) => m.structs[s].span,
                _ => Span::NONE,
            };
            let what = match d.0 > NESTED {
                true => text!("types that contain each other more than {NESTED} levels deep"),
                false => text!("a type with more than {MEMBERS} members"),
            };
            diags.push(Diag::unsupported(
                span,
                what,
                "keep the data in a buffer, and use smaller types",
            ));
            return None;
        }
        // Types are nearly always added after those that they contain, so this ends after a few rounds.
        if !changed {
            break;
        }
    }
    Some(())
}
