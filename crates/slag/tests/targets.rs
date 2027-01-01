//! What a host gets for one or several targets.

use crate::common::*;
use slag::base::List;
use slag::emit::dxil;
use slag::emit::spirv::{HeapStride, HeapStrides};
use slag::ir::{Cap, GlobalId, Lang, Platform, Stage};
use slag::{
    Answer, Code, CodeTarget, EntryRequest, Limits, Lines, Profile, Request, Status, Target,
};
use std::path::Path;

const LANGS: [(Lang, &str); 6] = [
    (Lang::Spirv, "spvasm"),
    (Lang::Metal, "metal"),
    (Lang::Wgsl, "wgsl"),
    (Lang::Glsl, "glsl"),
    (Lang::Hlsl, "hlsl"),
    (Lang::Dxil, "ll"),
];

fn target(lang: Lang) -> Target {
    let mut t = CodeTarget::new(Platform::new(lang));
    // A GLSL file has only one entry point, and so has a container of DXIL.
    t.separate = matches!(lang, Lang::Glsl | Lang::Dxil);
    Target::Code(t)
}

fn request_for(file: &str, entries: &[(&str, Stage)], langs: &[Lang]) -> Request {
    let mut r = request(file);
    for &(name, stage) in entries {
        r.entries.push(EntryRequest {
            module: 0,
            name: text(name),
            stage: Some(stage),
            arguments: List::new(),
        });
    }
    r.targets = langs.iter().map(|&l| target(l)).collect();
    r
}

/// The code as text, one after the other when there are several.
fn code_of(a: &Answer, target: usize) -> String {
    let texts = a.outputs[target].code.iter().map(|c| match c {
        Code::Text(t) => t.as_str().to_string(),
        Code::Spirv(words) => {
            let options = slag::emit::spirv::TextOptions::default();
            let text = slag::emit::spirv::disassemble(words, options);
            text.unwrap().as_str().into()
        }
        Code::Dxil(bytes) => {
            let module = dxil::read(dxil::container::bitcode(bytes).unwrap()).unwrap();
            dxil::print(&module).as_str().into()
        }
    });
    texts.collect::<Vec<String>>().join("\n")
}

/// Compares the code for all targets with the files next to the shader.
///
/// The files are what every machine has to produce, byte for byte.
/// `SLAG_BLESS=1` writes them anew.
/// `tools/validate.py` lets the validators of the platforms judge the code for the same shaders, so run it after that.
///
/// A first line `// targets: spirv metal-3.2 hlsl-6.10` names the languages that have what the shader uses, some with a version. Without it all have.
/// A second line `// capabilities: spvDescriptorHeapEXT` names what the targets have besides their versions.
fn check(name: &str, entries: &[(&str, Stage)]) {
    check_for(&LANGS, &format!("targets/{name}"), entries);
}

/// The same for some of the targets, with a file in any folder.
fn check_for(langs: &[(Lang, &str)], name: &str, entries: &[(&str, Stage)]) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    // The ending of a GLSL file says its stage.
    let endings = [
        "vert", "frag", "comp", "rgen", "rchit", "rahit", "rint", "rmiss", "rcall", "slang",
    ];
    let mut sources = endings.iter().map(|e| folder.join(name).with_extension(e));
    let source = sources.find(|p| p.exists()).unwrap();
    let file = format!("main.{}", source.extension().unwrap().to_str().unwrap());
    let source = std::fs::read_to_string(source).unwrap();
    let named = source.lines().next().unwrap_or_default();
    let named = named.strip_prefix("// targets: ");
    let words = named.map(|n| n.split(' ').map(|n| n.split_once('-').unwrap_or((n, ""))));
    let words: Option<Vec<(&str, &str)>> = words.map(|w| w.collect());
    let version = |l: Lang| match &words {
        Some(all) => all.iter().find(|n| n.0 == l.name()).map(|n| n.1),
        None => Some(""),
    };
    let is_named = |l: &&(Lang, &str)| version(l.0).is_some();
    let langs: Vec<(Lang, &str)> = langs.iter().filter(is_named).copied().collect();
    let targets: Vec<Lang> = langs.iter().map(|l| l.0).collect();
    let mut request = request_for(&file, entries, &targets);
    for t in &mut request.targets {
        let Target::Code(t) = t else { unreachable!() };
        let platform = &mut t.layout.platform;
        if let Some((major, minor)) = version(platform.lang).and_then(|v| v.split_once('.')) {
            platform.version = (major.parse().unwrap(), minor.parse().unwrap());
        }
        // Without an entry point, the functions with `export` are all that there is.
        t.library |= entries.is_empty();
        t.separate &= !entries.is_empty();
    }
    let has = source
        .lines()
        .nth(1)
        .and_then(|l| l.strip_prefix("// capabilities: "));
    for name in has.into_iter().flat_map(|names| names.split(' ')) {
        for t in &mut request.targets {
            let Target::Code(t) = t else { unreachable!() };
            t.capabilities.push(Cap::find(name).unwrap());
        }
    }
    // The modules that come with slag may change, so the user has to ask for them. A file of the host would hide one.
    request.experimental = ["import slang.", "import experimental."]
        .iter()
        .any(|w| source.contains(w));
    request.complete = true;
    let answer = session(&[(&*file, &*source)]).compile(&request);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let mut wrong = Vec::new();
    for (i, (_, ending)) in langs.iter().enumerate() {
        let now = code_of(&answer, i);
        let path = folder.join(name).with_extension(ending);
        if std::env::var_os("SLAG_BLESS").is_some() {
            std::fs::write(&path, &now).unwrap();
        }
        if std::fs::read_to_string(&path).unwrap_or_default() != now {
            wrong.push(path);
        }
    }
    assert!(wrong.is_empty(), "these files differ: {wrong:#?}");
}

#[test]
fn surface() {
    check(
        "surface",
        &[
            ("vertex_main", Stage::Vertex),
            ("fragment_main", Stage::Fragment),
        ],
    );
}

#[test]
fn blocks_of_glsl() {
    check("glsl_blocks", &[("main", Stage::Compute)]);
    check("glsl_memory", &[("main", Stage::Compute)]);
    check("glsl_counters", &[("main", Stage::Compute)]);
    check("glsl_storage", &[("main", Stage::Compute)]);
    check("glsl_small_blocks", &[("main", Stage::Compute)]);
    check("glsl_written", &[("main", Stage::Compute)]);
}

#[test]
fn stages_of_glsl() {
    check("glsl_two_colors", &[("main", Stage::Fragment)]);
    check("glsl_targets", &[("main", Stage::Fragment)]);
    check("glsl_layers", &[("main", Stage::Vertex)]);
    check("glsl_layers_drawn", &[("main", Stage::Fragment)]);
}

#[test]
fn single_samples_of_images_are_written() {
    check("written_samples", &[("main", Stage::Compute)]);
    check("moved_samples", &[("main", Stage::Compute)]);
    check("far_gathers", &[("main", Stage::Compute)]);
    check("one_sampler", &[("main", Stage::Compute)]);
    check("texels_in_memory", &[("main", Stage::Compute)]);
    check("glsl_samples", &[("main", Stage::Compute)]);
}

#[test]
fn views_that_are_drawn_at_once() {
    let entries = [("place", Stage::Vertex), ("shade", Stage::Fragment)];
    check("views", &entries);
}

#[test]
fn loops_that_are_written_out() {
    let entries = [("blur", Stage::Fragment), ("find", Stage::Fragment)];
    check("unrolled_loops", &entries);
    check("tables_of_offsets", &[("blur", Stage::Fragment)]);
}

#[test]
fn a_gather_takes_an_offset_from_the_host() {
    check("late_offsets", &[("shade", Stage::Fragment)]);
}

#[test]
fn nodes_of_a_work_graph() {
    let entries = ["spread", "gather", "tiles", "ticks"].map(|name| (name, Stage::Node));
    check("nodes", &entries);
}

#[test]
fn nodes_multiply_with_loops() {
    check("products_in_nodes", &[("run", Stage::Node)]);
}

#[test]
fn accessors_that_give_a_place() {
    check("ref_accessors", &[("main", Stage::Compute)]);
}

/// What a call gives back to an object of a dynamic type.
#[test]
fn objects_that_a_call_changes() {
    check("changed_objects", &[("main", Stage::Compute)]);
}

#[test]
fn lengths_that_the_host_sets() {
    check("late_lengths", &[("main", Stage::Compute)]);
    check("late_lengths_shared", &[("main", Stage::Compute)]);
}

#[test]
fn asked_by_browsers() {
    check("asked_by_browsers", &[("sums", Stage::Compute)]);
}

#[test]
fn waves() {
    check("waves", &[("sets", Stage::Compute)]);
    check("clusters", &[("clusters", Stage::Compute)]);
}

#[test]
fn buffers_with_a_counter() {
    check("queues", &[("main", Stage::Compute)]);
}

#[test]
fn exports() {
    check("exports", &[]);
}

#[test]
fn exported_types() {
    check("exported_types", &[]);
}

#[test]
fn exported_words() {
    check("exported_words", &[]);
}

#[test]
fn exported_textures() {
    check("exported_textures", &[]);
}

#[test]
fn exported_arrays() {
    check("exported_arrays", &[]);
}

#[test]
fn exported_buffers() {
    check("exported_buffers", &[]);
}

#[test]
fn exported_counters() {
    check("exported_counters", &[]);
}

#[test]
fn exported_meshes() {
    check("exported_meshes", &[]);
}

#[test]
fn exported_sizes_of_meshes() {
    check("exported_sizes_of_meshes", &[]);
}

#[test]
fn exported_state() {
    check("exported_state", &[]);
}

#[test]
fn first_values() {
    check("first_values", &[("fill", Stage::Compute)]);
}

#[test]
fn numbered_descriptors() {
    check("numbered_descriptors", &[("fill", Stage::Compute)]);
}

#[test]
fn payload_attributes() {
    check("payload_attributes", &[("shoot", Stage::RayGeneration)]);
}

#[test]
fn helper_lanes() {
    check("helper_lanes", &[("shade", Stage::Fragment)]);
}

#[test]
fn atomics() {
    check("atomics", &[("orders", Stage::Compute)]);
    check(
        "orders",
        &[("work", Stage::Compute), ("paint", Stage::Fragment)],
    );
}

#[test]
fn a_component_of_a_number_has_its_address() {
    check("atomics_on_components", &[("count", Stage::Compute)]);
}

#[test]
fn textures_hold_long_integers() {
    check("textures_of_long_integers", &[("draw", Stage::Compute)]);
}

#[test]
fn a_switch_takes_integers_of_every_size() {
    check("switches_on_other_integers", &[("choose", Stage::Compute)]);
}

#[test]
fn a_vector_of_one_multiplies_a_matrix() {
    check("factors_of_one", &[("multiply", Stage::Compute)]);
}

#[test]
fn threads_exchange_truth_values_and_bits() {
    check("waves_of_bits", &[("exchange", Stage::Compute)]);
}

#[test]
fn any_thread_of_a_quad_can_be_read() {
    check("threads_of_a_quad", &[("look", Stage::Compute)]);
}

#[test]
fn floats_can_be_moved_atomically() {
    check("floats_in_atomics", &[("move", Stage::Compute)]);
}

#[test]
fn instructions_of_spirv() {
    let compute = Stage::Compute;
    let entries = [
        ("places", compute),
        ("numbers_of_all_kinds", compute),
        ("texels", Stage::Fragment),
    ];
    check("spirv_blocks", &entries);
}

/// Nothing else uses these variables, and they are still there.
#[test]
fn instructions_find_variables_by_their_location() {
    check("spirv_block_locations", &[("main", Stage::RayGeneration)]);
}

/// A thread can go on in another subgroup after it has started a ray, so the validation of Vulkan wants to see that every load looks again.
/// The memory model decides whether the variable or each load says it.
#[test]
fn instructions_look_again_at_what_changes() {
    let source = "RWStructuredBuffer<uint> b;
[shader(\"raygeneration\")] void run() { b[0] = spirv_asm
{
    OpCapability GroupNonUniform;
    %first:$$uint = OpLoad builtin(SubgroupLocalInvocationId : uint);
    %second:$$uint = OpLoad builtin(SubgroupLocalInvocationId : uint) Nontemporal;
    %launch:$$uint3 = OpLoad builtin(LaunchIdKHR : uint3);
    %x:$$uint = OpCompositeExtract %launch 0;
    %sum:$$uint = OpIAdd %first %second;
    result:$$uint = OpIAdd %sum %x;
}; }";
    let with = |capability: Option<&str>| {
        let entries = [("run", Stage::RayGeneration)];
        let mut r = request_for("m.slang", &entries, &[Lang::Spirv]);
        let Target::Code(t) = &mut r.targets[0] else {
            unreachable!()
        };
        t.capabilities
            .extend(capability.map(|c| Cap::find(c).unwrap()));
        let a = session(&[("m.slang", source)]).compile(&r);
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        let code = code_of(&a, 0);
        let has = |line: &str| code.lines().any(|l| l.trim_start().contains(line));
        [
            has("OpDecorate %SubgroupLocalInvocationId Volatile"),
            has("OpLoad %uint %SubgroupLocalInvocationId Volatile"),
            has("OpLoad %uint %SubgroupLocalInvocationId Volatile|Nontemporal"),
            has("OpLoad %v3uint %LaunchIdKHR Volatile"),
        ]
    };
    assert_eq!(with(None), [true, false, false, false]);
    assert_eq!(with(Some("vk_mem_model")), [false, true, true, false]);
}

/// Only the instructions that use such a constant change. The types that a block names are no values, and stay what they are.
#[test]
fn a_block_can_name_types_beside_a_constant_that_is_computed() {
    let source = "RWStructuredBuffer<float> b;
        interface IRows { static const int count; }
        int asked() { return int(b[2]); }
        struct Computed : IRows { static const int count = asked(); }
        float twice<R : IRows>(float x)
        {
            return spirv_asm { result:$$float = OpExtInst glsl450 Ldexp $x $(R.count) };
        }
        [shader(\"compute\")] [numthreads(1, 1, 1)] void run() { b[0] = twice<Computed>(b[1]); }";
    let r = request_for("main.slang", &[("run", Stage::Compute)], &[Lang::Spirv]);
    let a = session(&[("main.slang", source)]).compile(&r);
    assert_eq!(pages(&a), "");
    assert!(code_of(&a, 0).contains("Ldexp"));
}

#[test]
fn numbers_of_a_newer_spirv_can_ask_for_anything() {
    // The grammar has no decoration with this number, and no way to read memory with this bit.
    let source = "RWStructuredBuffer<uint> b;
        [shader(\"compute\")] [numthreads(1, 1, 1)] void run()
        {
            static const uint NEWER = 65000;
            static const uint NEWER_BIT = 0x40000000;
            uint x = b[1];
            b[0] = spirv_asm
            {
                %y:$$uint = OpCopyObject $x;
                OpDecorate %y !NEWER 1 2 3;
                result:$$uint = OpLoad &b[0] !NEWER_BIT 4 5
            };
        }";
    let mut r = request("main.slang");
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(Lang::Spirv)))]);
    let a = session(&[("main.slang", source)]).compile(&r);
    assert_eq!(pages(&a), "");
    let Code::Spirv(words) = &a.outputs[0].code[0] else {
        panic!("this is no SPIR-V");
    };
    assert!(words.windows(4).any(|w| w == [65000, 1, 2, 3]));
    assert!(words.windows(3).any(|w| w == [0x4000_0000, 4, 5]));
}

/// A branch that a target leaves out may contain them.
#[test]
fn instructions_of_spirv_are_only_for_spirv() {
    let source = |around: &str| {
        let block = "spirv_asm { result:$$uint = OpIAdd $x $x }";
        let (before, after) = around.split_once('@').unwrap();
        format!(
            "RWStructuredBuffer<uint> b;
            uint twice(uint x) {{ {before} return {block}; {after} }}
            [shader(\"compute\")] [numthreads(1, 1, 1)] void run(uint3 i : SV_DispatchThreadID) {{ b[0] = twice(i.x); }}"
        )
    };
    let chosen = source("__target_switch { case spirv: @ default: return x + x; }");
    for (lang, _) in LANGS {
        let compile = |source: &str| {
            let request = request_for("main.slang", &[("run", Stage::Compute)], &[lang]);
            session(&[("main.slang", source)]).compile(&request)
        };
        let answer = compile(&chosen);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        let answer = compile(&source("@"));
        let expected: &[&str] = if lang == Lang::Spirv { &[] } else { &["S0508"] };
        assert_eq!(codes(&answer), expected, "{}", pages(&answer));
    }
}

#[test]
fn arguments_in_shared_memory() {
    check("shared_counts", &[("tally", Stage::Compute)]);
    check("shared_parts", &[("spread", Stage::Compute)]);
    check(
        "shared_places_in_methods",
        &[("compute_main", Stage::Compute)],
    );
}

/// A function whose parameters are the same variable stands in the place of its call where the language would copy them.
#[test]
fn one_variable_for_two_parameters() {
    check("one_variable_twice", &[("main", Stage::Compute)]);
}

#[test]
fn textures_that_atomic_instructions_change() {
    check(
        "texels",
        &[("count", Stage::Compute), ("show", Stage::Compute)],
    );
}

#[test]
fn coherent_memory() {
    check("coherent", &[("sweep", Stage::Compute)]);
}

/// A later version of Metal has a word for it, and in the memory model of Vulkan every access says it.
#[test]
fn coherent_memory_in_other_models() {
    let source = "globallycoherent RWStructuredBuffer<uint> b;
globallycoherent RWTexture2D<uint> t; RWTexture2D<uint> plain;
[shader(\"compute\")] [numthreads(1, 1, 1)] void run(uint3 i : SV_DispatchThreadID)
{ b[i.x] = b[i.y] + t[i.xy]; t[i.yx] = 1; plain[i.xy] = 2; }";
    let mut r = request_for(
        "m.slang",
        &[("run", Stage::Compute)],
        &[Lang::Metal, Lang::Spirv],
    );
    for t in &mut r.targets {
        let Target::Code(t) = t else { unreachable!() };
        match t.layout.platform.lang {
            Lang::Metal => t.layout.platform.version = (3, 2),
            _ => t.capabilities.push(Cap::find("vk_mem_model").unwrap()),
        }
    }
    let a = session(&[("m.slang", source)]).compile(&r);
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    let metal = code_of(&a, 0);
    assert!(metal.contains("uint coherent(device) device* b"), "{metal}");
    let texture = "texture2d<uint, access::read_write, memory_coherence_device> t";
    assert!(metal.contains(texture), "{metal}");
    let spirv = code_of(&a, 1);
    assert!(spirv.contains("OpMemoryModel Logical Vulkan"), "{spirv}");
    assert!(!spirv.contains(" Coherent"), "{spirv}");
    for (words, count) in [
        ("MakePointerVisible|NonPrivatePointer", 1),
        ("MakePointerAvailable|NonPrivatePointer", 1),
        ("MakeTexelVisible|NonPrivateTexel", 1),
        ("MakeTexelAvailable|NonPrivateTexel", 1),
        ("NonPrivateTexel", 3),
    ] {
        assert_eq!(spirv.matches(words).count(), count, "{words}: {spirv}");
    }
}

#[test]
fn subpasses() {
    check("attachments", &[("resolve", Stage::Fragment)]);
    check("samples", &[("resolve", Stage::Fragment)]);
}

#[test]
fn normalized_texels_become_the_numbers_of_the_program() {
    check("fractions_of_half", &[("main", Stage::Compute)]);
}

#[test]
fn tables_of_constants() {
    check("tables", &[("search", Stage::Compute)]);
}

#[test]
fn lists_that_change() {
    check("kept_lists", &[("search", Stage::Compute)]);
}

#[test]
fn functions_that_stay_apart() {
    check("functions_apart", &[("main", Stage::Compute)]);
}

#[test]
fn loops_that_are_the_same_for_all_threads() {
    let entries = [("main", Stage::Compute), ("shade", Stage::Fragment)];
    check("alike_loops", &entries);
}

#[test]
fn a_loop_can_call_a_function_with_many_ways_out_between_two_rounds() {
    check("calls_in_steps", &[("main", Stage::Compute)]);
}

#[test]
fn a_struct_ends_where_the_layout_ends_it() {
    check("structs_of_mixed_sizes", &[("gather", Stage::Compute)]);
    check("structs_in_tight_buffers", &[("gather", Stage::Compute)]);
}

#[test]
fn a_field_can_use_the_rest_of_a_register() {
    check("places_in_registers", &[("light", Stage::Compute)]);
}

#[test]
fn texels_that_a_sample_reads() {
    check("residency", &[("shade", Stage::Fragment)]);
    check("residency_of_buffers", &[("gather", Stage::Compute)]);
    check("residency_of_texels", &[("shade", Stage::Fragment)]);
    check("feedback", &[("shade", Stage::Fragment)]);
    check("footprints", &[("ask", Stage::Fragment)]);
}

#[test]
fn printed_texts() {
    check("printed", &[("run", Stage::Compute)]);
    let one = "RWStructuredBuffer<uint64_t> all;
[shader(\"compute\")] [numthreads(1, 1, 1)] void run() { printf(\"%llu of %d\", all[0], all[1]); }";
    let r = request_for("m.slang", &[("run", Stage::Compute)], &[Lang::Hlsl]);
    let text = code_of(&session(&[("m.slang", one)]).compile(&r), 0);
    assert!(text.contains("printf(\"%lu of %ld\", "), "{text}");
    // A text with a width is not a part of the format.
    let source =
        "[shader(\"compute\")] [numthreads(1, 1, 1)] void run(uint3 i : SV_DispatchThreadID)
{ printf(\"%u %8s %8s\", i.x, \"left\", i.x == i.y ? \"left\" : \"left\"); }";
    let r = request_for("m.slang", &[("run", Stage::Compute)], &[Lang::Spirv]);
    let a = session(&[("m.slang", source)]).compile(&r);
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    let text = code_of(&a, 0);
    let named = |s: &str| {
        let end = text
            .lines()
            .find(|l| l.contains(&format!("OpString \"{s}\"")));
        end.and_then(|l| l.split_whitespace().next())
            .unwrap_or_else(|| panic!("{s}: {text}"))
    };
    let call = text.lines().find(|l| l.contains(" DebugPrintf ")).unwrap();
    let last = format!(" {0} {0}", named("left"));
    assert!(
        call.contains(named("%u %8s %8s")) && call.ends_with(&last),
        "{text}"
    );
}

/// Text that the compiler of the target would refuse is not written.
#[test]
fn what_the_next_compiler_would_refuse() {
    let size = "FeedbackTexture2D<SAMPLER_FEEDBACK_MIN_MIP> f;
[shader(\"fragment\")] float4 run() : SV_Target { uint w, h; f.GetDimensions(w, h); return w; }";
    let one_binding = "uniform Texture2D<float4>.Handle t; uniform SamplerState.Handle s;
[shader(\"fragment\")] float4 run(float2 at : AT) : SV_Target { return t.Sample(s, at); }";
    // The handle is coherent and not what it finds.
    let handle =
        "struct S { globallycoherent RWStructuredBuffer<uint>.Handle h[2]; }; ParameterBlock<S> s;
[shader(\"fragment\")] float4 run() : SV_Target { (*s.h[1])[0] = 1; return 1; }";
    let block = "struct S { RWTexture2D<float>.Handle h; }; globallycoherent ParameterBlock<S> s;
[shader(\"fragment\")] float4 run() : SV_Target { (*s.h)[uint2(0)] = 1; return 1; }";
    let texel = "Sampler2DShadow t; [shader(\"fragment\")] float4 run() : SV_Target { return t.Load(int3(0)); }";
    for (source, lang, what) in [
        (texel, Lang::Glsl, "GLSL has no way to read a texture"),
        (
            handle,
            Lang::Spirv,
            "coherent resources that a handle names",
        ),
        (block, Lang::Hlsl, "coherent resources that a handle names"),
        (size, Lang::Hlsl, "the size of a feedback texture"),
        (one_binding, Lang::Wgsl, "WebGPU has no way to declare"),
    ] {
        let r = request_for("m.slang", &[("run", Stage::Fragment)], &[lang]);
        let a = session(&[("m.slang", source)]).compile(&r);
        assert_ne!(a.status, Status::Ok);
        let said = pages(&a);
        let code = if what.contains("has no way") {
            "E55204"
        } else {
            "S0001"
        };
        assert!(said.contains(code) && said.contains(what), "{said}");
    }
}

/// The way back takes the number of steps from memory, so DXC would refuse to unroll it.
#[test]
fn only_the_way_forth_of_a_loop_is_unrolled() {
    let counts = |attribute: &str| {
        let source = format!(
            "RWStructuredBuffer<float> o;
            [Differentiable] float f(float x) {{ {attribute} for (int i = 0; i < 3; i++) x = x * x; return x; }}
            [shader(\"compute\")] [numthreads(1, 1, 1)] void run()
            {{ var x = diffPair(o[0]); bwd_diff(f)(x, 1.0); o[1] = x.d; }}"
        );
        let r = request_for("m.slang", &[("run", Stage::Compute)], &[Lang::Hlsl]);
        let a = session(&[("m.slang", &source)]).compile(&r);
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        let text = code_of(&a, 0);
        ["for(;;)", "[unroll]"].map(|w| text.matches(w).count())
    };
    assert_eq!(counts("[unroll]"), [2, 1]);
    // Here slag writes out the rounds itself.
    assert_eq!(counts("[ForceUnroll]"), [1, 0]);
}

#[test]
fn descriptors() {
    check("handles", &[("shade", Stage::Compute)]);
    check("handles_with_bindings", &[("shade", Stage::Compute)]);
    check("heaps", &[("gather", Stage::Compute)]);
    check("handles_to_pairs", &[("gather", Stage::Compute)]);
    check("native_heaps", &[("gather", Stage::Compute)]);
}

#[test]
fn pointers_with_layouts() {
    check("pointers_with_layouts", &[("main", Stage::Compute)]);
}

#[test]
fn textures_with_depths() {
    check("depth_levels", &[("shade", Stage::Fragment)]);
}

/// Programs that read DXIL and are not made from LLVM know only some forms of memory.
#[test]
fn dxil_memory() {
    check("dxil_memory", &[("main", Stage::Compute)]);
}

#[test]
fn textures_with_their_own_samplers() {
    check("combined", &[("mix_both", Stage::Compute)]);
}

#[test]
fn resources_that_the_program_chooses() {
    check("chosen_resources", &[("main", Stage::Compute)]);
}

#[test]
fn arrays_of_resources_can_be_empty() {
    check("arrays_without_elements", &[("run", Stage::Compute)]);
    check(
        "empty_arrays_in_data",
        &[("corner", Stage::Vertex), ("colour", Stage::Fragment)],
    );
}

#[test]
fn arrays_in_push_constants() {
    check("pushed_arrays", &[("run", Stage::Compute)]);
}

#[test]
fn numbers_that_are_smaller_than_those_of_the_language() {
    let entry = [("run", Stage::Compute)];
    check("small_atomics", &entry);
    check("small_textures", &entry);
}

#[test]
fn arrays_of_resources_can_forget_their_length() {
    check("open_arrays", &[("run", Stage::Compute)]);
}

#[test]
fn resources_never_set() {
    check("resources_never_set", &[("main", Stage::Compute)]);
}

#[test]
fn inputs_at_other_places() {
    let stage = Stage::Fragment;
    check("inputs", &[("vertices", stage), ("places", stage)]);
}

#[test]
fn accesses_in_the_order_of_primitives() {
    check("ordered", &[("blend", Stage::Fragment)]);
    check("section", &[("swap", Stage::Fragment)]);
}

/// Metal refuses the whole program when a kernel asks for the order of pixels.
#[test]
fn kernels_have_no_order_of_primitives_in_metal() {
    let source = "RasterizerOrderedStructuredBuffer<uint> counts;
[numthreads(4, 1, 1)] void main(uint3 at : SV_DispatchThreadID) { counts[at.x] += 1; }
[shader(\"fragment\")] void blend(float4 at : SV_Position) { counts[uint(at.x)] += 1; }";
    for (name, stage, count) in [("main", Stage::Compute, 0), ("blend", Stage::Fragment, 1)] {
        let request = request_for("m.slang", &[(name, stage)], &[Lang::Metal]);
        let a = session(&[("m.slang", source)]).compile(&request);
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        let Code::Text(text) = &a.outputs[0].code[0] else {
            panic!("MSL is a text");
        };
        assert_eq!(text.matches("raster_order_group").count(), count, "{text}");
    }
}

#[test]
fn rays_that_a_shader_follows_itself() {
    check(
        "queries",
        &[
            ("nearest", Stage::Compute),
            ("several", Stage::Compute),
            ("shade", Stage::Fragment),
        ],
    );
    check("query_extras", &[("main", Stage::Compute)]);
    check("ray_addresses", &[("main", Stage::Compute)]);
    check(
        "ray_flags",
        &[("ask", Stage::Compute), ("start", Stage::RayGeneration)],
    );
}

#[test]
fn hits_that_end_in_loops() {
    check("hits_that_end_in_loops", &[("main", Stage::AnyHit)]);
}

#[test]
fn rays_of_glsl() {
    check("glsl_queries", &[("main", Stage::Compute)]);
    check("glsl_passed_queries", &[("main", Stage::Compute)]);
    check("glsl_rays", &[("main", Stage::RayGeneration)]);
    check("glsl_hit", &[("main", Stage::ClosestHit)]);
    check("glsl_any_hit", &[("main", Stage::AnyHit)]);
    check("glsl_intersection", &[("main", Stage::Intersection)]);
    check("glsl_miss", &[("main", Stage::Miss)]);
    check("glsl_callable", &[("main", Stage::Callable)]);
    check("glsl_hit_objects", &[("main", Stage::RayGeneration)]);
    check(
        "glsl_hit_objects_of_one_vendor",
        &[("main", Stage::RayGeneration)],
    );
}

#[test]
fn shaders_that_rays_run() {
    check(
        "ray_stages",
        &[
            ("start", Stage::RayGeneration),
            ("sky", Stage::Miss),
            ("shade", Stage::ClosestHit),
            ("filter", Stage::AnyHit),
            ("intersect", Stage::Intersection),
            ("lamp", Stage::Callable),
        ],
    );
    check("ray_programs", &[("start", Stage::RayGeneration)]);
    check(
        "empty_payloads",
        &[("start", Stage::RayGeneration), ("sky", Stage::Miss)],
    );
    check(
        "ray_payloads",
        &[
            ("every", Stage::RayGeneration),
            ("number", Stage::Miss),
            ("numbers", Stage::Miss),
            ("none", Stage::Miss),
            ("without", Stage::Miss),
            ("part", Stage::ClosestHit),
            ("place", Stage::ClosestHit),
            ("both", Stage::AnyHit),
            ("change", Stage::Callable),
            ("empty", Stage::Intersection),
        ],
    );
}

#[test]
fn stages_that_make_vertices() {
    let (geometry, mesh) = (Stage::Geometry, Stage::Mesh);
    check("geometry", &[("layers", geometry), ("centers", geometry)]);
    check(
        "tessellation",
        &[
            ("points", Stage::Hull),
            ("surface", Stage::Domain),
            ("line_points", Stage::Hull),
        ],
    );
    check(
        "mesh",
        &[
            ("start", Stage::Amplification),
            ("triangles", mesh),
            ("border", mesh),
        ],
    );
    check(
        "bare_points",
        &[
            ("points", Stage::Hull),
            ("surface", Stage::Domain),
            ("corner", geometry),
            ("face", mesh),
        ],
    );
}

#[test]
fn cooperative_vectors() {
    let entry = [("run", Stage::Compute)];
    check("coop_vectors", &entry);
    check("coop_vectors_at", &entry);
    check("coop_products", &entry);
    check("coop_products_at", &entry);
    check("coop_products_dxil", &entry);
    check("coop_gradients", &entry);
}

/// Another compiler reads these versions of HLSL, and it takes less.
#[test]
fn hlsl_before_shader_model_6() {
    check(
        "shader_model_5",
        &[
            ("places", Stage::Compute),
            ("rounds", Stage::Compute),
            ("ways", Stage::Compute),
            ("types", Stage::Compute),
            ("vertices", Stage::Vertex),
            ("colors", Stage::Fragment),
            ("points", Stage::Hull),
        ],
    );
}

/// Released compilers of HLSL have the products from shader model 6.10 on. Before that a loop calculates the same.
#[test]
fn products_in_hlsl_depend_on_the_shader_model() {
    let compile = |version| {
        let entries = [("run", Stage::Compute)];
        let mut r = request_for("m.slang", &entries, &[Lang::Hlsl]);
        let Target::Code(t) = &mut r.targets[0] else {
            unreachable!()
        };
        t.layout.platform.version = version;
        let source = include_str!("targets/coop_products.slang");
        code_of(&session(&[("m.slang", source)]).compile(&r), 0)
    };
    let header = "#include <dx/linalg.h>";
    assert!(!compile((6, 9)).contains(header));
    assert!(compile((6, 10)).contains(header));
    // Nobody chose a shader model.
    assert_eq!(compile((0, 0)), compile((6, 10)));
}

/// Every language has its own unit for the place of a matrix.
#[test]
fn cooperative_matrices_among_other_numbers() {
    check("matrices_among_others", &[("run", Stage::Compute)]);
}

#[test]
fn cooperative_matrices_in_empty_arrays() {
    check("matrices_in_empty_arrays", &[("run", Stage::Compute)]);
}

#[test]
fn a_mesh_with_primitives_that_have_no_members() {
    check("mesh_without_members", &[("build", Stage::Mesh)]);
}

#[test]
fn cooperative_matrices() {
    let entry = [("run", Stage::Compute)];
    check("coop_matrices", &entry);
    check("coop_matrices_kept", &entry);
    check("coop_matrices_wide", &entry);
    check("coop_matrices_at", &entry);
    check("coop_matrix_length", &[("measure", Stage::Compute)]);
}

#[test]
fn library_modules() {
    check("library_neural", &[("computeMain", Stage::Compute)]);
}

#[test]
fn groups_of_threads() {
    let stage = Stage::Compute;
    check("groups", &[("small", stage), ("large", stage)]);
}

#[test]
fn the_size_of_a_group_has_no_sign() {
    let source = "[numthreads(3000000000, 1u - 4, 4294967297)] void main() { }";
    let langs = [Lang::Spirv, Lang::Wgsl];
    let request = request_for("main.slang", &[("main", Stage::Compute)], &langs);
    let answer = session(&[("main.slang", source)]).compile(&request);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    assert!(code_of(&answer, 0).contains("LocalSize 3000000000 4294967293 1"));
    assert!(code_of(&answer, 1).contains("@workgroup_size(3000000000, 4294967293, 1)"));
}

#[test]
fn a_group_without_threads_cannot_start() {
    let source = "[numthreads(1, 4294967296, 1)] void main() { }";
    let request = request_for("main.slang", &[("main", Stage::Compute)], &[Lang::Spirv]);
    let answer = session(&[("main.slang", source)]).compile(&request);
    assert_eq!(answer.status, Status::Failed);
    assert!(pages(&answer).contains("E31102"), "{}", pages(&answer));
}

#[test]
fn clocks_and_ends() {
    check("stops", &[("run", Stage::Compute)]);
}

#[test]
fn particles() {
    check("particles", &[("step_main", Stage::Compute)]);
}

#[test]
fn blocks() {
    check("blocks", &[("main", Stage::Compute)]);
    check("arrays_in_blocks", &[("draw", Stage::Compute)]);
}

#[test]
fn target_code() {
    check("target_code", &[("pixel", Stage::Fragment)]);
}

#[test]
fn target_code_spirv() {
    check("target_code_spirv", &[("pixel", Stage::Fragment)]);
}

#[test]
fn what_one_target_needs_is_nothing_to_the_others() {
    check("needs_of_other_targets", &[("main", Stage::Compute)]);
}

#[test]
fn instructions() {
    check("instructions", &[("pixel", Stage::Fragment)]);
}

#[test]
fn lists() {
    check("lists", &[("main", Stage::Compute)]);
}

#[test]
fn pointers_between_stages() {
    let entries = [("place", Stage::Vertex), ("shade", Stage::Fragment)];
    check("pointers_between_stages", &entries);
    check("long_numbers_between_stages", &entries);
}

#[test]
fn material() {
    check("material", &[("fragment_main", Stage::Fragment)]);
}

#[test]
fn resources_behind_numbers_and_without_a_type() {
    let entry = [("computeMain", Stage::Compute)];
    check("resources_in_memory", &entry);
    check("untyped_resources", &entry);
    check("blocks_of_resources", &entry);
    check("buffers_from_addresses", &[("move", Stage::Compute)]);
}

#[test]
fn constants() {
    let entry = [("compute_main", Stage::Compute)];
    check("constants", &entry);
    let [spirv, metal, wgsl, glsl, ..] = LANGS;
    check_for(&[spirv, metal, wgsl, glsl], "constants/group_size", &entry);
    check_for(&[metal, wgsl], "constants/dependent", &entry);
}

#[test]
fn what_a_target_cannot_leave_to_the_host_is_an_error_for_that_target() {
    let refused = |source, langs: &[Lang]| {
        let entry = [("compute_main", Stage::Compute)];
        let request = request_for("m.slang", &entry, langs);
        let a = session(&[("m.slang", source)]).compile(&request);
        let errors = a.messages.iter().filter(|m| m.code.as_str() != "E39019");
        let errors = errors.map(|m| (m.code.to_string(), m.targets.to_vec(), m.place.line));
        errors.collect::<Vec<_>>()
    };
    // Nobody knows the size of a group without the constants.
    let langs = [Lang::Spirv, Lang::Hlsl];
    let sizes = refused(include_str!("constants/group_size.slang"), &langs);
    assert_eq!(sizes, [("E55205".into(), vec![1], 11)]);
    // These two store one number for each constant.
    let langs = [Lang::Spirv, Lang::Metal, Lang::Glsl];
    let defaults = refused(include_str!("constants/dependent.slang"), &langs);
    let at = |line| ("E57008".to_string(), vec![0, 2], line);
    assert_eq!(defaults, [at(6), at(7)]);
}

#[test]
fn pointers() {
    let entry = [("compute_main", Stage::Compute)];
    let [spirv, metal, _, glsl, ..] = LANGS;
    check_for(&[spirv, metal], "pointers/aligned", &entry);
    check_for(&[metal], "pointers/bytes", &entry);
    check_for(&[spirv, metal], "pointers/chains", &entry);
    check_for(&[spirv], "pointers/coherent", &entry);
    check_for(&[spirv, metal, glsl], "pointers/dispatched", &entry);
    check_for(&[spirv, metal, glsl], "pointers/filled", &entry);
    check_for(&[spirv, metal], "pointers/handles", &entry);
    check_for(&[spirv, metal], "pointers/kept", &entry);
    check_for(&[spirv], "pointers/lent", &entry);
    check_for(&[spirv, metal, glsl], "pointers/nothing", &entry);
    check_for(&[spirv, metal, glsl], "pointers/nowhere", &entry);
    check_for(&[spirv, metal, glsl], "pointers/open", &entry);
    check_for(&[spirv, metal, glsl], "pointers/optional", &entry);
    check_for(&[spirv, metal], "pointers/places", &entry);
    check_for(&[spirv, metal, glsl], "pointers/printed", &entry);
    check_for(&[spirv, glsl], "pointers/references", &entry);
    check_for(&[spirv, metal], "pointers/shared", &entry);
    check_for(&[spirv, metal, glsl], "pointers/starts", &entry);
    check_for(&[spirv, glsl], "pointers/tail", &entry);
    check_for(&[spirv, metal], "pointers/untyped", &entry);
}

#[test]
fn the_reflection_tells_where_each_target_binds_the_parameters() {
    let source = include_str!("targets/surface.slang");
    let langs = [Lang::Spirv, Lang::Metal, Lang::Hlsl];
    let entries = [("fragment_main", Stage::Fragment)];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &entries, &langs));
    let places = |target: usize| -> Vec<String> {
        let r = a.outputs[target].reflection.as_ref().unwrap();
        let of = &r.reflection;
        let one = |&p: &GlobalId| {
            let b = &of.layouts.binding(p, &[])[0];
            let name = r.names.get(of.globals[p].name.unwrap());
            format!("{name} {:?} {}", b.class, b.index)
        };
        of.params.iter().map(one).collect()
    };
    assert_eq!(
        places(0),
        [
            "Frame Descriptor 0",
            "albedo Descriptor 1",
            "linear_sampler Descriptor 2"
        ]
    );
    assert_eq!(
        places(1),
        [
            "Frame MetalBuffer 0",
            "albedo MetalTexture 0",
            "linear_sampler MetalSampler 0"
        ]
    );
    assert_eq!(
        places(2),
        [
            "Frame ConstantRegister 0",
            "albedo ResourceRegister 0",
            "linear_sampler SamplerRegister 0"
        ]
    );
}

/// The marks are those of upstream, which counts everything in a buffer with resources as used once its data is.
#[test]
fn the_json_says_which_parameters_an_entry_point_uses() {
    let source = "struct Paint { float4 tint; Texture2D<float4> image; }
struct Noise { Texture2D<float4> image; }
cbuffer Plain { float gain; }
cbuffer Mixed { float bias; Texture2D<float4> depths; }
ParameterBlock<Paint> paint;
ParameterBlock<Noise> noise;
ConstantBuffer<Paint> other;
RWStructuredBuffer<float4> result;
[numthreads(1, 1, 1)] void main()
{
    result[0] = depths[uint2(0, 0)] + noise.image[uint2(0, 0)] + other.tint;
}";
    let langs = [Lang::Spirv, Lang::Metal, Lang::Hlsl, Lang::Hlsl];
    let mut r = request_for("m.slang", &[("main", Stage::Compute)], &langs);
    let Target::Code(newer) = &mut r.targets[3] else {
        unreachable!()
    };
    newer.layout.platform.version = (6, 0);
    let a = session(&[("m.slang", source)]).compile(&r);
    let marks = |target: usize| {
        let json = a.outputs[target].reflection.as_ref().unwrap().json();
        let json = json.unwrap();
        let mut marks: Vec<(String, Vec<String>)> = Vec::new();
        for line in json.lines() {
            if let Some((_, name)) = line.split_once("\"name\": \"") {
                marks.push((name.split('"').next().unwrap().into(), Vec::new()));
            }
            for (_, mark) in line
                .match_indices("\"used\": ")
                .map(|(i, m)| line.split_at(i + m.len()))
            {
                marks.last_mut().unwrap().1.push(mark[..1].into());
            }
        }
        marks.retain(|m| !m.1.is_empty());
        let marks = marks
            .iter()
            .map(|(name, used)| format!("{name} {}", used.join(" ")));
        marks.collect::<Vec<_>>().join(", ")
    };
    assert_eq!(
        marks(0),
        "Plain 0, Mixed 0, paint 0, noise 0, other 1, result 1"
    );
    assert_eq!(
        marks(1),
        "Plain 0, Mixed 0 1, paint 0, noise 1, other 1 1, result 1"
    );
    // Only from shader model 5.1 on, a block has a space of its own.
    assert_eq!(
        marks(2),
        "Plain 0, Mixed 0 1, paint 0 0, noise 1, other 1 1, result 1"
    );
    assert_eq!(
        marks(3),
        "Plain 0, Mixed 0 1, paint 0, noise 0, other 1 1, result 1"
    );
}

/// Only the host reads these, so what it gets is all that they do.
#[test]
fn the_json_gives_the_attributes_that_a_program_declares() {
    let shared = "module shared;
[__AttributeUsage(_AttributeTargets.Var)] public struct RangeAttribute { float low; float high = 1; }
public enum Unit { Meter, Second = 5 }";
    let source = "import shared;
static const int LAYERS = 3;
[__AttributeUsage(_AttributeTargets.Struct)] struct GroupAttribute { String name; int order = LAYERS * 2; }
[__AttributeUsage(_AttributeTargets.Var)] struct UnitAttribute { Unit unit; bool is_shown; }
[__AttributeUsage(_AttributeTargets.Param)] struct SourceAttribute { String name; }
[__AttributeUsage(_AttributeTargets.Function)] struct CostAttribute { uint cost; }
[Group(\"a \\\"b\\\" \\\\ é\")] struct Material { [Range(-0.5)] [Unit(Unit.Second, true)] float height; }
[Range(0.25h, LAYERS)] ConstantBuffer<Material> material;
[Unit(Unit.Meter, false)] RWStructuredBuffer<float> result;
[Cost(LAYERS)] [RootSignature(\"CBV(b0)\")] [numthreads(1, 1, 1)]
void main([Source(\"list\")] uniform float scale) { result[0] = material.height * scale; }";
    let entries = [("main", Stage::Compute)];
    let files = [("m.slang", source), ("shared.slang", shared)];
    let a = session(&files).compile(&request_for("m.slang", &entries, &[Lang::Hlsl]));
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    let json = a.outputs[0].reflection.as_ref().unwrap().json();
    // An attribute is an object with a name and a list of arguments.
    let json = json.unwrap();
    let text = json.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut found = Vec::new();
    for (i, mark) in text.match_indices("\"userAttribs\": [ ") {
        let list = &text[i + mark.len()..];
        for part in list[..list.find("] } ]").unwrap()]
            .split("{ \"name\": \"")
            .skip(1)
        {
            let (name, args) = part.split_once("\", \"arguments\": [ ").unwrap();
            let args = args.split(']').next().unwrap().trim_end();
            let one = format!("{name}({args})");
            if !found.contains(&one) {
                found.push(one);
            }
        }
    }
    assert_eq!(
        found,
        [
            "Range(0.250000, 3.000000)",
            "Range(-0.500000, 1.000000)",
            "Unit(5, 1)",
            "Group(\"a \\\"b\\\" \\\\ é\", 6)",
            "Unit(0, 0)",
            "Source(\"list\")",
            "Cost(3)",
            "RootSignature(\"CBV(b0)\")",
        ]
    );
}

/// A host compiles the entry points of a program one by one, and needs one list that serves all of them.
#[test]
fn the_json_lists_the_texts_of_the_whole_program() {
    let shared = "module shared;
public int other() { return getStringHash(\"another module\"); }";
    let source = "import shared;
RWStructuredBuffer<int> result;
int unused() { return getStringHash(\"nobody calls it\"); }
struct Holder { int get() { return getStringHash(\"a method\"); } }
[numthreads(1, 1, 1)] void main() { result[0] = getStringHash(\"used\") + getStringHash(\"used\"); }
[numthreads(1, 1, 1)] void second() { result[0] = getStringHash(\"the other entry point\") + other(); }";
    let entries = [("main", Stage::Compute)];
    let files = [("m.slang", source), ("shared.slang", shared)];
    let a = session(&files).compile(&request_for("m.slang", &entries, &[Lang::Spirv]));
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    let json = a.outputs[0].reflection.as_ref().unwrap().json().unwrap();
    let list = json.split("\"hashedStrings\": {").nth(1).unwrap();
    let list = &list[..list.find('}').unwrap()];
    let mut found: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
    found.sort();
    assert_eq!(
        found,
        [
            "a method",
            "another module",
            "nobody calls it",
            "the other entry point",
            "used"
        ]
    );
}

/// The value of an interface is a struct, so the text is a member of what the function takes.
#[test]
fn a_text_can_be_a_member_on_its_way_to_the_hash() {
    let source = "interface INamed { int hash(); }
extension String : INamed { int hash() { return getStringHash(this); } }
struct Pair { int first; String second; }
int hashOf(INamed n) { return n.hash(); }
int secondOf(Pair p) { return getStringHash(p.second); }
RWStructuredBuffer<int> result;
[numthreads(1, 1, 1)] void main()
{
    result[0] = hashOf(\"a\");
    Pair p = { 1, \"a\" };
    result[1] = secondOf(p);
    result[2] = getStringHash(\"a\");
}";
    let entries = [("main", Stage::Compute)];
    let request = request_for("m.slang", &entries, &[Lang::Metal]);
    let a = session(&[("m.slang", source)]).compile(&request);
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    let metal = code_of(&a, 0);
    let stores = metal
        .lines()
        .filter_map(|l| l.trim().strip_prefix("result_0["));
    let values: Vec<&str> = stores.map(|l| l.split_once(" = ").unwrap().1).collect();
    assert_eq!(values.len(), 3, "{metal}");
    assert!(values.iter().all(|v| *v == values[0]), "{metal}");
}

/// What a loop only reads is kept once, so it is still known which buffer it is.
#[test]
fn the_derivative_of_a_loop_can_use_a_buffer_from_outside() {
    let source = "struct Place : IDifferentiablePtrType
{
    typealias Differential = Place;
    RWStructuredBuffer<float>.Handle buffer;
    uint start;
}
[BackwardDerivative(read_back)] float read(Place p, uint i) { return p.buffer[p.start + i]; }
void read_back(DifferentialPtrPair<Place> p, uint i, float d) { p.d.buffer[p.d.start + i] += d; }
[Differentiable] float sum(Place p, uint n)
{
    float all = 0;
    [MaxIters(3)] for (uint i = 0; i < n; i++) all += read(p, i);
    return all;
}
uniform RWStructuredBuffer<float>.Handle values;
[numthreads(1, 1, 1)] void main()
{
    let p = DifferentialPtrPair<Place>({ values, 0 }, { values, 2 });
    bwd_diff(sum)(p, 2, 1.5);
}";
    let langs = [Lang::Metal, Lang::Hlsl, Lang::Glsl];
    let request = request_for("m.slang", &[("main", Stage::Compute)], &langs);
    let a = session(&[("m.slang", source)]).compile(&request);
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
}

/// The host passes such a variable apart from the others, whether its type says that it is a buffer or not.
#[test]
fn push_constants_are_apart_from_other_variables() {
    let source = "struct P { float4 color; int count; }
[[vk::push_constant]] P params;
float scale;
int twice() { return params.count * 2; }
[shader(\"fragment\")] float4 main() : SV_Target { return params.color * twice() * scale; }";
    let entries = [("main", Stage::Fragment)];
    let langs = [Lang::Glsl, Lang::Metal];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &entries, &langs));
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    let glsl = code_of(&a, 0);
    assert!(
        glsl.contains("layout(push_constant)\nlayout(std430) uniform block_P_0"),
        "{glsl}"
    );
    let metal = code_of(&a, 1);
    assert_eq!(metal.matches("[[buffer(").count(), 2, "{metal}");
    let r = a.outputs[0].reflection.as_ref().unwrap();
    let params = r.reflection.params[0];
    let place = r.reflection.layouts.binding(params, &[])[0].class;
    assert_eq!(format!("{place:?}"), "PushConstant");
}

/// Up to SPIR-V 1.5 a pixel ends where it is discarded, and nothing after that is in the module.
#[test]
fn a_block_of_push_constants_counts_only_where_it_is_read() {
    let mixed = "[[vk::push_constant]] ConstantBuffer<float4> tint;
[shader(\"fragment\")] float4 shade(float4 at : SV_Position, uniform float k) : SV_Target
{
    float4 c = k;
    if (at.x > 10) { discard; c += tint; }
    return c;
}";
    let two = "[[vk::push_constant]] ConstantBuffer<float4> tint;
[[vk::push_constant]] ConstantBuffer<float4> light;
[shader(\"fragment\")] float4 shade() : SV_Target { return tint * light; }";
    let compile = |source: &str, lang: Lang, version: Option<(u8, u8)>| {
        let mut request = request_for("m.slang", &[("shade", Stage::Fragment)], &[lang]);
        for t in &mut request.targets {
            let Target::Code(t) = t else { unreachable!() };
            let platform = &mut t.layout.platform;
            platform.version = version.unwrap_or(platform.version);
        }
        pages(&session(&[("m.slang", source)]).compile(&request))
    };
    assert_eq!(compile(mixed, Lang::Spirv, Some((1, 5))), "");
    let refused = [
        (mixed, Lang::Spirv, Some((1, 6))),
        (mixed, Lang::Glsl, None),
        (two, Lang::Spirv, None),
        (two, Lang::Glsl, None),
        (two, Lang::Wgsl, None),
    ];
    for (source, lang, version) in refused {
        let said = compile(source, lang, version);
        let is_right = said.starts_with("error[E39033]: 'shade' uses 2 blocks");
        assert!(is_right, "{lang:?} {version:?}: {said}");
    }
    // The parameters of an entry point are a uniform buffer in WGSL.
    assert_eq!(compile(mixed, Lang::Wgsl, None), "");
    for lang in [Lang::Hlsl, Lang::Metal] {
        assert_eq!(compile(two, lang, None), "");
    }
}

/// Two forms of a generic function have the same name, and a pipeline could name neither of them.
#[test]
fn entry_points_with_one_name_need_a_code_each() {
    let source = "RWStructuredBuffer<uint> b;
interface IPlace { static const uint place; }
struct First : IPlace { static const uint place = 0; }
struct Second : IPlace { static const uint place = 1; }
[shader(\"compute\")] [numthreads(1, 1, 1)] void mark<P : IPlace>() { b[P.place] = 1; }";
    let twice = [("mark", Stage::Compute); 2];
    for (lang, _) in LANGS {
        let compile = |separate| {
            let mut r = request_for("m.slang", &twice, &[lang]);
            for (e, argument) in r.entries.iter_mut().zip(["First", "Second"]) {
                e.arguments.push(text(argument));
            }
            let Target::Code(t) = &mut r.targets[0] else {
                unreachable!()
            };
            t.separate = separate;
            session(&[("m.slang", source)]).compile(&r)
        };
        let together = compile(false);
        let refused = if lang == Lang::Glsl {
            "S0001"
        } else {
            "E55204"
        };
        assert_eq!(codes(&together), [refused], "{lang:?}");
        let each = compile(true);
        assert_eq!(each.status, Status::Ok, "{lang:?}: {}", pages(&each));
        assert_eq!(each.outputs[0].code.len(), 2);
    }
}

/// The host can ask for other names in the code, but a diagnostic is for whoever writes the source.
#[test]
fn diagnostics_say_the_names_of_the_source() {
    let source = "[[vk::push_constant]] ConstantBuffer<float4> tint;
[[vk::push_constant]] ConstantBuffer<float4> light;
[shader(\"fragment\")] float4 shade() : SV_Target { return tint * light; }";
    for lang in [Lang::Spirv, Lang::Glsl] {
        let mut request = request_for("m.slang", &[("shade", Stage::Fragment)], &[lang]);
        for t in &mut request.targets {
            let Target::Code(t) = t else { unreachable!() };
            t.entry_name = Some(text("main"));
            t.hides_names = true;
        }
        let said = pages(&session(&[("m.slang", source)]).compile(&request));
        for part in ["'shade' uses 2", "'tint' is one", "'light' is one"] {
            assert!(said.contains(part), "{lang:?}: {said}");
        }
    }
}

#[test]
fn images_have_the_format_that_their_declaration_names() {
    let source =
        "struct Images { [format(\"rgba8\")] RWTexture2D<float4> a; RWTexture2D<float4> b; }
ParameterBlock<Images> images;
[vk::image_format(\"rgba16f\")] RWTexture2D<float4> c;
[format(\"rgb10a2\")] RWTexture2D<float4> d[2];
RWTexture2D<unorm float2> e;
void clear(RWTexture2D<float4> t) { t[uint2(0)] = 0; }
[numthreads(1, 1, 1)] void main([format(\"r16f\")] uniform RWTexture2D<float4> f)
{ clear(images.a); clear(images.b); clear(c); clear(d[1]); clear(f); e[uint2(0)] = 0; }";
    let main = [("main", Stage::Compute)];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &[Lang::Glsl]));
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    let glsl = code_of(&a, 0);
    let formats: Vec<&str> = glsl
        .split("\n\n")
        .filter(|part| part.contains("image2D "))
        .map(|part| &part["layout(".len()..part.find(')').unwrap()])
        .collect();
    let expected = ["rgba8", "rgba32f", "rgba16f", "rgb10_a2", "rg8", "r16f"];
    assert_eq!(formats, expected, "{glsl}");

    let source = "[format(\"rgba9\")] RWTexture2D<float4> t; [numthreads(1, 1, 1)] void main() {}";
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &[Lang::Glsl]));
    let codes: Vec<&str> = a.messages.iter().map(|m| m.code.as_str()).collect();
    assert_eq!(codes, ["E31101"]);
}

/// Metal keeps the resource itself where other targets have its number.
#[test]
fn handles_can_differ_between_threads_on_metal() {
    let source = "struct P { Texture2D<float4>.Handle t; SamplerState.Handle s; }
ParameterBlock<P> p; RWStructuredBuffer<float4> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{ o[0] = nonuniform(p.t).SampleLevel(nonuniform(p.s), float2(0), 0); }";
    let main = [("main", Stage::Compute)];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &[Lang::Metal]));
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    assert!(code_of(&a, 0).contains(".sample("));
}

#[test]
fn atomics_on_unsigned_texels_take_signed_values() {
    let source = "RWBuffer<uint> t;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint i : SV_GroupIndex)
{ InterlockedAdd(t[i], -int(i)); }";
    let main = [("main", Stage::Compute)];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &[Lang::Glsl]));
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    let glsl = code_of(&a, 0);
    assert!(
        glsl.contains(
            "imageAtomicAdd(t_0, int(gl_LocalInvocationIndex), -gl_LocalInvocationIndex)"
        ),
        "{glsl}"
    );
}

/// The library declares each function once for all textures, so this depends on the type and on the target.
#[test]
fn textures_have_only_what_their_shape_and_their_texels_allow() {
    let declared = "Texture3D<float> solid; TextureCube<float> cube; Texture2D<int> whole;
SamplerState s; SamplerComparisonState c;";
    let said = |call: &str, lang: Lang| {
        let main = "[shader(\"pixel\")] float4 main(float3 at : AT) : SV_Target";
        let source = format!("{declared}\n{main} {{ return {call}; }}");
        let request = request_for("m.slang", &[("main", Stage::Fragment)], &[lang]);
        let a = session(&[("m.slang", source.as_str())]).compile(&request);
        let codes: Vec<String> = a.messages.iter().map(|m| m.code.to_string()).collect();
        match a.status {
            Status::Ok => code_of(&a, 0),
            _ => codes.join(" "),
        }
    };
    let all = [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Metal, Lang::Wgsl];
    for lang in all {
        assert_eq!(said("solid.Gather(s, at)", lang), "E41400", "{lang:?}");
        let absent = match lang {
            Lang::Metal => "E55204",
            _ => "E41400",
        };
        assert_eq!(said("solid.SampleCmp(c, at, 0)", lang), absent, "{lang:?}");
        assert_eq!(
            said("cube.Sample(s, at, int2(1, 0))", lang),
            "E41400",
            "{lang:?}"
        );
        // An offset of nothing is no offset.
        assert!(
            said("cube.Sample(s, at, int2(0))", lang).contains("main"),
            "{lang:?}"
        );
        let samples_whole = matches!(lang, Lang::Spirv | Lang::Glsl | Lang::Metal);
        let answer = said("whole.Sample(s, at.xy)", lang);
        assert_eq!(answer != "E41400", samples_whole, "{lang:?}");
        let answer = said("cube.Load(int4(1, 2, 3, 0)) + cube[uint3(at)]", lang);
        match lang {
            Lang::Metal => {
                assert!(answer.contains(".read(uint3(_S1.at_0).xy, uint3(_S1.at_0).z, "))
            }
            _ => assert_eq!(answer, "E41400 E41400", "{lang:?}"),
        }
    }
}

/// What a target cannot do with an attribute is said, and never left out in silence.
#[test]
fn attributes_say_how_threads_work_together() {
    let said = |attribute: &str, stage: Stage, body: &str, lang: Lang| {
        let main = match stage {
            Stage::Fragment => "[shader(\"pixel\")] float main(float x : X) : SV_Target",
            _ => "[shader(\"compute\")] [numthreads(16, 4, 1)] void main()",
        };
        let source = format!("RWBuffer<float> o;\n[{attribute}] {main} {{ {body} }}");
        let request = request_for("m.slang", &[("main", stage)], &[lang]);
        let a = session(&[("m.slang", source.as_str())]).compile(&request);
        let codes: Vec<String> = a.messages.iter().map(|m| m.code.to_string()).collect();
        let code = match a.status {
            Status::Ok => code_of(&a, 0),
            _ => String::new(),
        };
        (codes.join(" "), code)
    };
    let all = [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Metal, Lang::Wgsl];
    let lines = |attribute: &str, stage, body: &str, wanted: &[&str]| {
        for (lang, wanted) in all.into_iter().zip(wanted) {
            let (codes, code) = said(attribute, stage, body, lang);
            let found = match wanted.strip_prefix('!') {
                Some(codes_wanted) => codes == codes_wanted,
                None => code.contains(wanted),
            };
            assert!(found, "{attribute} {lang:?}: {codes}\n{code}");
        }
    };
    let (compute, fragment) = (Stage::Compute, Stage::Fragment);
    let words = [
        "",
        "",
        "[WaveSize(16)]",
        "!E56113 E40100",
        "@subgroup_size(16)",
    ];
    lines("WaveSize(16)", compute, "", &words);
    lines("WaveSize(32)", compute, "", &["", "", "", "", "!E56114"]);
    lines("WaveSize(5)", compute, "", &["!E31103"; 5]);
    for (range, written) in [
        ("WaveSize(8, 64)", "[WaveSize(8, 64)]"),
        ("WaveSize(8, 64, 32)", "[WaveSize(8, 64, 32)]"),
        ("WaveSize(16, 16)", "[WaveSize(16)]"),
    ] {
        lines(range, compute, "", &["", "", written]);
    }
    let words = ["PostDepthCoverage", "layout(post_depth_coverage) in;"];
    let paint = "return x;";
    lines("postdepthcoverage", fragment, paint, &words);
    for lang in &all[2..] {
        let (codes, _) = said("postdepthcoverage", fragment, paint, *lang);
        assert!(codes.starts_with("E50062"), "{lang:?}: {codes}");
    }
    let words = ["RequireFullQuadsKHR", "layout(full_quads) in;"];
    lines("RequireFullQuads", fragment, paint, &words);
    let words = ["MaximallyReconvergesKHR", "[[maximally_reconverges]]"];
    lines("MaximallyReconverges", compute, "", &words);
    let words = [
        "QuadDerivativesKHR",
        "layout(quad_derivatives) in;",
        "QuadAny(",
    ];
    lines(
        "noinline",
        fragment,
        "return QuadAny(x > 1) ? ddx(x) : 0;",
        &words,
    );
    let slope = "o[0] = ddx(o[1]);";
    let words = [
        "DerivativeGroupQuadsKHR",
        "derivative_group_quadsNV",
        " ddx(",
    ];
    lines("noinline", compute, slope, &words);
    lines("DerivativeGroupQuad", compute, slope, &words);
    let words = [
        "DerivativeGroupLinearKHR",
        "derivative_group_linearNV",
        "!E55204",
    ];
    lines("DerivativeGroupLinear", compute, slope, &words);
    let both = "DerivativeGroupLinear] [DerivativeGroupQuad";
    lines(both, compute, slope, &["!E31212"; 3]);
    // The depth is tested only for the pixels of a fragment shader.
    let (_, code) = said("earlydepthstencil", compute, "", Lang::Hlsl);
    assert!(!code.contains("earlydepthstencil"), "{code}");
}

/// They change how fast a shader is, and not what it computes, so a target without a word for them gets nothing.
#[test]
fn hints_at_jumps_reach_the_target() {
    let source = "RWBuffer<int> o;
[shader(\"compute\")] [numthreads(4, 1, 1)] void main(int i : SV_GroupIndex)
{
    int n = i;
    [branch] if (i > 1) n += o[7];
    [flatten] if (i > 2) n += o[8];
    [unroll] for (int k = 0; k < 4; k++) n += k * n;
    [loop] while (n < 20) n += i + 1;
    [branch] switch (n) { case 1: o[1] = 3; break; default: o[2] = 3; break; }
    o[i] = n;
}";
    let expected: [(Lang, &[&str]); 4] = [
        (
            Lang::Spirv,
            &[
                " DontFlatten",
                " Flatten",
                " Unroll",
                " DontUnroll",
                " DontFlatten",
            ],
        ),
        (
            Lang::Glsl,
            &[
                "[[dont_flatten]]\n    if",
                "[[flatten]]\n    if",
                "[[unroll]]\n    for",
                "[[dont_unroll]]\n    for",
                "[[dont_flatten]]\n    switch",
            ],
        ),
        (
            Lang::Hlsl,
            &[
                "[branch]\n    if",
                "[flatten]\n    if",
                "[unroll]\n    for",
                "[loop]\n    for",
                "[branch]\n    switch",
            ],
        ),
        (Lang::Metal, &["kernel"]),
    ];
    for (lang, words) in expected {
        let request = request_for("m.slang", &[("main", Stage::Compute)], &[lang]);
        let a = session(&[("m.slang", source)]).compile(&request);
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        let code = code_of(&a, 0);
        let mut rest = code.as_str();
        for word in words {
            let at = rest.find(word).unwrap_or_else(|| panic!("{word}\n{code}"));
            rest = &rest[at + word.len()..];
        }
    }
}

/// A program cannot change the library, so its first use of a function is the place to look at.
#[test]
fn a_target_refuses_code_of_the_library_where_the_program_calls_it() {
    let source = "[format(\"r32f\")] RWTexture2D<float> t;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    float before;
    t.InterlockedAddF32(uint2(0), 1, before);
}";
    let request = request_for("m.slang", &[("main", Stage::Compute)], &[Lang::Metal]);
    let a = session(&[("m.slang", source)]).compile(&request);
    let refused = a.messages.iter().find(|m| m.code.as_str() == "E55204");
    assert_eq!(refused.map(|m| m.place.line), Some(5), "{}", pages(&a));
}

/// The arithmetic can lie before the place that has the word, and what has no part in its value stays free.
#[test]
fn precise_values_are_computed_as_written() {
    let source = "RWStructuredBuffer<float> o;
struct V { precise float4 pos : SV_Position; float free : F; }
float twice(float x) { return x * 2 + 1; }
void give(out float r, float a) { r = a * a; }
[shader(\"compute\")] [numthreads(1, 1, 1)] void local()
{
    float before = o[0] * o[1];
    float free = o[2] * o[3];
    precise float r = before + 1;
    o[4] = r - free;
}
[shader(\"compute\")] [numthreads(1, 1, 1)] void calls()
{
    precise float r = twice(o[0]);
    precise float s;
    give(s, o[1]);
    o[2] = r - s;
}
[shader(\"vertex\")] V member(float3 a : A)
{
    V v;
    v.pos = float4(a * a, 1);
    v.free = a.x + a.y;
    return v;
}
[shader(\"vertex\")] V whole(float3 a : A)
{
    return { float4(a * a, 1), a.x + a.y };
}
[shader(\"vertex\")] void given(float3 a : A, out precise float4 pos : SV_Position)
{
    pos = float4(a * a, 1);
}
[shader(\"vertex\")] precise float4 result(float3 a : A) : SV_Position
{
    return float4(a * a, 1);
}
[shader(\"compute\")] [numthreads(1, 1, 1)] void nothing()
{
    o[0] = o[1] * o[2] + o[3];
}";
    let entries = [
        ("local", Stage::Compute, 2),
        ("calls", Stage::Compute, 3),
        ("member", Stage::Vertex, 1),
        ("whole", Stage::Vertex, 1),
        ("given", Stage::Vertex, 1),
        ("result", Stage::Vertex, 1),
        ("nothing", Stage::Compute, 0),
    ];
    let langs = [
        (Lang::Spirv, " NoContraction"),
        (Lang::Hlsl, "precise float"),
        (Lang::Glsl, "precise "),
    ];
    for (entry, stage, count) in entries {
        for (lang, word) in langs {
            let request = request_for("m.slang", &[(entry, stage)], &[lang]);
            let a = session(&[("m.slang", source)]).compile(&request);
            assert_eq!(a.status, Status::Ok, "{}", pages(&a));
            assert!(a.messages.is_empty(), "{}", pages(&a));
            let code = code_of(&a, 0);
            assert_eq!(code.matches(word).count(), count, "{entry}\n{code}");
        }
        // These two cannot promise everything.
        for (lang, word) in [(Lang::Metal, "fp contract(off)"), (Lang::Wgsl, "precise")] {
            let request = request_for("m.slang", &[(entry, stage)], &[lang]);
            let a = session(&[("m.slang", source)]).compile(&request);
            assert_eq!(a.status, Status::Ok, "{}", pages(&a));
            let warns = a.messages.iter().any(|m| m.code.as_str() == "E56005");
            assert_eq!(warns, count > 0, "{}", pages(&a));
            let says = code_of(&a, 0).contains(word);
            assert_eq!(says, count > 0 && lang == Lang::Metal);
        }
    }
    // The host can want it for everything.
    let mut request = request_for("m.slang", &[("nothing", Stage::Compute)], &[Lang::Spirv]);
    let Target::Code(t) = &mut request.targets[0] else {
        unreachable!()
    };
    t.is_exact = true;
    let a = session(&[("m.slang", source)]).compile(&request);
    assert_eq!(code_of(&a, 0).matches(" NoContraction").count(), 2);
}

#[test]
fn matrices_in_both_orders() {
    check("matrices_in_both_orders", &[("calculate", Stage::Compute)]);
}

/// An address of one type would be no address of the other, although both are the same struct of the source.
#[test]
fn a_struct_behind_several_pointers_is_one_type_of_metal() {
    let scene = "uniform Scene* scene;";
    let holders = "StructuredBuffer<Holder> holders;";
    for [first, second] in [[scene, holders], [holders, scene]] {
        let source = format!(
            r#"
struct Scene {{ Texture2D<float> picture; uint count; }}
struct Node {{ Node* next; Scene scene; }}
struct Holder {{ Node* first; uint count; }}
{first}
{second}
RWStructuredBuffer<uint> result;
[shader("compute")] [numthreads(1, 1, 1)]
void main() {{ result[0] = scene->count + holders[0].count; }}
"#
        );
        let request = request_for("m.slang", &[("main", Stage::Compute)], &[Lang::Metal]);
        let done = session(&[("m.slang", &source)]).compile(&request);
        assert_eq!(done.status, Status::Ok, "{}", pages(&done));
        let code = code_of(&done, 0);
        assert_eq!(code.matches("struct Scene_").count(), 1, "{code}");
    }
}

/// Another thread can write the rest of a value at the same time, so nothing may write back what it has read of it.
#[test]
fn parts_of_shared_matrices() {
    check("parts_of_shared_matrices", &[("main", Stage::Compute)]);
}

#[test]
fn inputs_of_one_type() {
    check("inputs_of_one_type", &[("mixes", Stage::Vertex)]);
}

#[test]
fn factors_in_vectors() {
    check("factors_in_vectors", &[("corners", Stage::Hull)]);
}

#[test]
fn factors_of_other_numbers() {
    let names = ["first", "second", "third"];
    check("factors_of_other_numbers", &names.map(|n| (n, Stage::Hull)));
}

#[test]
fn types_without_values() {
    check("types_without_values", &[("compute", Stage::Compute)]);
}

#[test]
fn indexes_known_late() {
    check("indexes_known_late", &[("compute", Stage::Compute)]);
}

#[test]
fn empty_data() {
    check("empty_data", &[("compute", Stage::Compute)]);
}

#[test]
fn given_vectors() {
    check("given_vectors", &[("compute", Stage::Compute)]);
}

#[test]
fn chosen_in_vertices() {
    check("chosen_in_vertices", &[("builds", Stage::Mesh)]);
}

#[test]
fn many_zeros() {
    check("many_zeros", &[("main", Stage::Compute)]);
    check("zeros_among_values", &[("main", Stage::Compute)]);
}

#[test]
fn numbers_without_a_type() {
    check("numbers_without_a_type", &[("main", Stage::Compute)]);
}

#[test]
fn pointers_to_open_arrays() {
    check("pointers_to_open_arrays", &[("main", Stage::Compute)]);
}

#[test]
fn resources_behind_addresses() {
    check("resources_behind_addresses", &[("main", Stage::Compute)]);
}

#[test]
fn sizes_of_handles() {
    check("sizes_of_handles", &[("main", Stage::Compute)]);
}

#[test]
fn sums_of_counters() {
    let entries = [("main", Stage::Compute), ("paint", Stage::Fragment)];
    check("sums_of_counters", &entries);
}

#[test]
fn statics_with_constructors() {
    check("statics_with_constructors", &[("run", Stage::Compute)]);
}

#[test]
fn hlsl_in_a_glsl_file() {
    check("hlsl_in_a_glsl_file", &[("main", Stage::Vertex)]);
}

#[test]
fn parts_of_texels() {
    check("parts_of_texels", &[("paint", Stage::Compute)]);
}

#[test]
fn many_distances() {
    let entries = [
        ("cuts", Stage::Vertex),
        ("builds", Stage::Mesh),
        ("colors", Stage::Fragment),
    ];
    check("many_distances", &entries);
}

/// What `tests/dxc.rs` also runs, where there is a compiler for the HLSL.
#[test]
fn matrices_that_others_see() {
    let stages = [
        ("vertices", Stage::Vertex),
        ("copies", Stage::Geometry),
        ("colors", Stage::Fragment),
        ("points", Stage::Hull),
        ("surface", Stage::Domain),
    ];
    check("borders_of_stages", &stages);
    let meshes = [
        ("sendsOwn", Stage::Amplification),
        ("sendsShared", Stage::Amplification),
        ("draws", Stage::Mesh),
    ];
    check("borders_of_meshes", &meshes);
    let rays = [
        ("start", Stage::RayGeneration),
        ("hits", Stage::ClosestHit),
        ("mayEnd", Stage::AnyHit),
        ("misses", Stage::Miss),
        ("answers", Stage::Callable),
        ("cuts", Stage::Intersection),
    ];
    check("borders_of_rays", &rays);
    check("borders_of_nodes", &[("takes", Stage::Node)]);
    check("borders_of_functions", &[]);
}

#[test]
fn matrices_between_stages() {
    check(
        "turned",
        &[("turn", Stage::Vertex), ("show", Stage::Fragment)],
    );
}

/// A location has room for 128 bits, so longer vectors take two and what follows them moves on.
/// Only Khronos lets one variable have both.
#[test]
fn long_vectors_between_stages() {
    let entries = [("vertices", Stage::Vertex), ("pixels", Stage::Fragment)];
    check("wide_values", &entries);
    check("wide_integers", &entries);
}

/// The array of all distances has them in the order of their numbers, for each vertex where there are several.
#[test]
fn distances() {
    check(
        "distances",
        &[
            ("clip", Stage::Vertex),
            ("widen", Stage::Geometry),
            ("build", Stage::Mesh),
            ("fade", Stage::Fragment),
        ],
    );
}

#[test]
fn vertices_of_a_mesh_written_in_parts() {
    check("mesh_parts", &[("build", Stage::Mesh)]);
}

#[test]
fn what_goes_to_meshes() {
    let entries = [
        ("sends", Stage::Amplification),
        ("counts", Stage::Compute),
        ("turning", Stage::Amplification),
        ("takes", Stage::Mesh),
    ];
    check("mesh_payloads", &entries);
}

/// The coordinate of a texel can take what its offset has too much. That of a sample cannot, see the page of the same name.
#[test]
fn far_offsets_are_added() {
    check("far_offsets", &[("compute", Stage::Compute)]);
}

#[test]
fn inputs_are_evaluated_for_another_place() {
    let entries = [("fragment", Stage::Fragment), ("small", Stage::Fragment)];
    check("evaluated_inputs", &entries);
}

#[test]
fn barriers_without_a_group() {
    let entries = [("fragment", Stage::Fragment), ("compute", Stage::Compute)];
    check("barriers_without_groups", &entries);
}

#[test]
fn threads_of_a_wave_can_wait() {
    let entries = [("fragment", Stage::Fragment), ("compute", Stage::Compute)];
    check("barriers_of_waves", &entries);
}

#[test]
fn points_of_a_patch_can_wait() {
    check("waiting_in_patches", &[("hull", Stage::Hull)]);
}

#[test]
fn debuggers_can_be_stopped() {
    check("debug_breaks", &[("compute", Stage::Compute)]);
}

/// Direct3D refuses other numbers than 0, and the other targets have no place for them.
#[test]
fn numbers_behind_system_values_say_nothing() {
    let entries = [("vertex", Stage::Vertex), ("fragment", Stage::Fragment)];
    check("numbers_of_systems", &entries);
}

#[test]
fn a_place_in_a_quad_has_two_numbers() {
    let entries = [("domain", Stage::Domain), ("fragment", Stage::Fragment)];
    check("places_in_quads", &entries);
}

#[test]
fn outputs_leave_chosen_render_targets_alone() {
    check("targets_of_outputs", &[("fragment", Stage::Fragment)]);
    check(
        "targets_by_location",
        &[("paint", Stage::Fragment), ("name", Stage::Fragment)],
    );
}

#[test]
fn render_targets_get_numbers_that_they_can_hold() {
    check("numbers_of_targets", &[("paint", Stage::Fragment)]);
}

#[test]
fn small_numbers_go_between_stages() {
    check(
        "bytes_between_stages",
        &[("place", Stage::Vertex), ("paint", Stage::Fragment)],
    );
}

#[test]
fn values_of_the_hardware_become_the_numbers_of_the_program() {
    check(
        "values_of_other_numbers",
        &[
            ("clip", Stage::Vertex),
            ("count", Stage::Geometry),
            ("divide", Stage::Domain),
        ],
    );
}

#[test]
fn values_of_the_hardware_are_handed_on() {
    check(
        "handed_on",
        &[
            ("place", Stage::Vertex),
            ("shape", Stage::Hull),
            ("strip", Stage::Geometry),
            ("shade", Stage::Fragment),
        ],
    );
}

#[test]
fn constant_biases_end_where_the_hardware_does() {
    check("biases", &[("blur", Stage::Fragment)]);
}

#[test]
fn shading_rates() {
    check(
        "rates",
        &[
            ("place", Stage::Vertex),
            ("strip", Stage::Geometry),
            ("build", Stage::Mesh),
            ("shade", Stage::Fragment),
        ],
    );
}

#[test]
fn planes_and_sizes_in_meshes() {
    check(
        "planes_of_meshes",
        &[
            ("points", Stage::Mesh),
            ("triangles", Stage::Mesh),
            ("shade", Stage::Fragment),
        ],
    );
}

/// What the source writes keeps its number, and what follows from a semantic around it moves.
#[test]
fn values_with_one_semantic_get_numbers_of_their_own() {
    let source = "struct Material { float4 color; float4 glow; }
struct Painted { Material material : SV_Target0; float4 debug : SV_Target1; }
struct Shown { Material material : MATERIAL; float4 debug : material1; float4 place : SV_Position; float4 last : SV_Position; }
[shader(\"vertex\")] Shown show(float4 a : A, float4 b : B) { return { { a, b }, a + b, a - b, a * b }; }
[shader(\"fragment\")] Painted paint(Shown s) { return { s.material, s.debug }; }";
    let (vertex, pixel) = (("show", Stage::Vertex), ("paint", Stage::Fragment));
    let expected = [
        (vertex, Lang::Metal, "material_color_0 [[user(MATERIAL)]]"),
        (vertex, Lang::Metal, "debug_0 [[user(MATERIAL_1)]]"),
        (vertex, Lang::Metal, "material_glow_0 [[user(MATERIAL_2)]]"),
        (vertex, Lang::Metal, ", _S1.a_0 * _S1.b_0 };"),
        (vertex, Lang::Wgsl, ", _S1.a_0 * _S1.b_0);"),
        (vertex, Lang::Glsl, "vec4 _S2 = a_0 * b_0;"),
        (pixel, Lang::Metal, "material_glow_0 [[user(MATERIAL_2)]]"),
        (pixel, Lang::Metal, "material_color_1 [[color(0)]]"),
        (pixel, Lang::Metal, "debug_1 [[color(1)]]"),
        (pixel, Lang::Metal, "material_glow_1 [[color(2)]]"),
        (pixel, Lang::Wgsl, "@location(2) material_glow_1"),
        (pixel, Lang::Glsl, "layout(location = 2)\nout vec4"),
    ];
    for (main, lang, says) in expected {
        let request = request_for("m.slang", &[main], &[lang]);
        let a = session(&[("m.slang", source)]).compile(&request);
        let code = code_of(&a, 0);
        assert!(code.contains(says), "{says} is not in\n{code}");
    }
}

/// A host binds the buffers of vertices by the numbers of the reflection.
#[test]
fn inputs_of_a_vertex_are_counted_whatever_number_their_semantic_has() {
    let source = "struct In { float3 a : POSITION0; float3 b : NORMAL0; float3 c : POSITION1; float d : TEXCOORD2; };
[shader(\"vertex\")] float4 main(In i) : SV_Position { return float4(i.a + i.b + i.c, i.d); }";
    let expected = [
        (
            Lang::Wgsl,
            [
                "@location(0) a_0",
                "@location(1) b_0",
                "@location(2) c_0",
                "@location(3) d_0",
            ],
        ),
        (
            Lang::Metal,
            [
                "a_0 [[attribute(0)]]",
                "b_0 [[attribute(1)]]",
                "c_0 [[attribute(2)]]",
                "d_0 [[attribute(3)]]",
            ],
        ),
    ];
    for (lang, places) in expected {
        let request = request_for("m.slang", &[("main", Stage::Vertex)], &[lang]);
        let code = code_of(&session(&[("m.slang", source)]).compile(&request), 0);
        for place in places {
            assert!(code.contains(place), "{place} is not in\n{code}");
        }
    }
}

/// Vulkan has these numbers, and the other targets go by the semantics.
#[test]
fn the_source_can_choose_the_places_of_outputs() {
    let run = |source: &str, main: (&str, Stage), lang: Lang| {
        let request = request_for("m.slang", &[main], &[lang]);
        let a = session(&[("m.slang", source)]).compile(&request);
        let codes: Vec<String> = a.messages.iter().map(|m| m.code.to_string()).collect();
        match a.status {
            Status::Ok => code_of(&a, 0),
            _ => codes.join(" "),
        }
    };
    let blend = |first: &str, second: &str| {
        format!(
            "struct Colors {{ [[{first}]] float4 color : SV_Target0; [[{second}]] float4 factor : SV_Target1; }}
[shader(\"pixel\")] Colors main(float4 v : V) {{ return {{ v, v * 2 }}; }}"
        )
    };
    let main = ("main", Stage::Fragment);
    let two = blend("vk::location(2)", "vk::location(2), vk::index(1)");
    let expected = [
        (Lang::Spirv, "_color Location 2"),
        (Lang::Spirv, "_factor Location 2"),
        (Lang::Spirv, "_factor Index 1"),
        (Lang::Glsl, "layout(location = 2)\nout vec4"),
        (Lang::Glsl, "layout(location = 2, index = 1)\nout vec4"),
        (Lang::Hlsl, "factor_0 : SV_Target1;"),
        (Lang::Metal, "factor_0 [[color(1)]];"),
        (Lang::Wgsl, "@location(1) factor_0"),
    ];
    for (lang, says) in expected {
        let code = run(&two, main, lang);
        assert!(code.contains(says), "{code}");
    }
    let same = blend("vk::location(1)", "vk::location(1)");
    assert_eq!(run(&same, main, Lang::Spirv), "S0502");
    let third = blend("vk::location(1)", "vk::location(1), vk::index(2)");
    assert_eq!(run(&third, main, Lang::Spirv), "S0701");

    let vertex = "struct Out { [[vk::invariant]] float4 place : SV_Position; [[vk::invariant]] float3 light : LIGHT; }
[shader(\"vertex\")] Out main(float3 at : AT) { return { float4(at * 2, 1), at }; }";
    let main = ("main", Stage::Vertex);
    let expected = [
        (Lang::Spirv, "OpDecorate %gl_Position Invariant"),
        (Lang::Spirv, "_light Invariant"),
        (Lang::Glsl, "invariant gl_Position;"),
        (Lang::Glsl, "invariant layout(location = 0)\nout vec3"),
        (Lang::Metal, "[[position, invariant]]"),
        (Lang::Wgsl, "@builtin(position) @invariant"),
        // It has no word for this, but exact arithmetic gives the same in all shaders.
        (Lang::Hlsl, "precise float3"),
    ];
    for (lang, says) in expected {
        let code = run(vertex, main, lang);
        assert!(code.contains(says), "{code}");
    }
    let index = vertex.replace(
        "vk::invariant]] float3",
        "vk::location(1), vk::index(1)]] float3",
    );
    assert!(run(&index, main, Lang::Spirv).starts_with("S0701"));
    // Nothing depends on the number of an input, so only a warning says that it is useless.
    let index = vertex.replace("float3 at", "[[vk::location(1), vk::index(1)]] float3 at");
    assert!(run(&index, main, Lang::Spirv).contains("%at Location 1"));

    let offsets = "static const int far = 8;
struct Item { [[vk::offset(far * 2)]] float a; [[vk::offset(0)]] float b; float c; }
RWStructuredBuffer<Item> items;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { items[0].a = items[1].b; }";
    let main = ("main", Stage::Compute);
    let expected = [
        (Lang::Spirv, "OpMemberDecorate %Item_std430 0 Offset 16"),
        (Lang::Spirv, "OpMemberDecorate %Item_std430 1 Offset 0"),
        (Lang::Spirv, "OpMemberDecorate %Item_std430 2 Offset 4"),
        (
            Lang::Glsl,
            "float b_0;\n    float c_0;\n    uint pad_0;\n    uint pad_1;\n    float a_0;",
        ),
        (Lang::Hlsl, "float a_0;\n    float b_0;\n    float c_0;"),
    ];
    for (lang, says) in expected {
        let code = run(offsets, main, lang);
        assert!(code.contains(says), "{code}");
    }
}

/// Only the vertex shader has the number from the hardware.
#[test]
fn a_vertex_shader_can_pass_the_number_of_its_instance_on() {
    let source = "struct V { float4 place : SV_Position; uint id : SV_InstanceID; }
[shader(\"vertex\")] V vs(uint id : SV_InstanceID) { return { float4(0), id }; }
[shader(\"pixel\")] float4 ps(V v) : SV_Target { return v.id; }";
    let main = [("vs", Stage::Vertex), ("ps", Stage::Fragment)];
    let expected = [
        (Lang::Spirv, "OpDecorate %v_id Location 0"),
        (Lang::Glsl, "flat layout(location = 0)\nin uint v_id_0;"),
        (Lang::Hlsl, "nointerpolation uint id_2 : SV_InstanceID;"),
        (Lang::Metal, "[[flat]] uint id_1 [[user(SV_INSTANCEID)]];"),
        (Lang::Wgsl, "@interpolate(flat) @location(0)"),
    ];
    for (lang, says) in expected {
        let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &[lang]));
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        let code = code_of(&a, 0);
        assert!(code.contains(says), "{code}");
    }
}

#[test]
fn a_fragment_shader_knows_how_often_it_runs() {
    let source = "[shader(\"pixel\")] float4 main(float2 at : SV_VulkanSamplePosition, int2 size : SV_FragSize, int most : SV_FragInvocationCount, uint device : SV_DeviceIndex) : SV_Target
{ return float4(at, size) * most + device; }";
    let main = [("main", Stage::Fragment)];
    let langs = [Lang::Spirv, Lang::Glsl, Lang::Metal];
    let answer = |l| session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &[l]));
    let [spirv, glsl, metal] = langs.map(answer);
    for name in [
        "SamplePosition",
        "FragSizeEXT",
        "FragInvocationCountEXT",
        "DeviceIndex",
    ] {
        assert!(
            code_of(&spirv, 0).contains(&format!("BuiltIn {name}")),
            "{name}"
        );
        assert!(code_of(&glsl, 0).contains(&format!("gl_{name}")), "{name}");
    }
    assert_eq!(metal.status, Status::Failed);
    assert!(metal.messages.iter().all(|m| &*m.code == "E55202"));
}

/// What comes after the last number, only the compiler of the language would refuse, with a message about code that nobody has written.
#[test]
fn what_a_source_numbers_has_a_last_number() {
    let compute = "[shader(\"compute\")] [numthreads(1, 1, 1)] void main()";
    let buffer = "RWStructuredBuffer<float> b;";
    let pixel = "[shader(\"pixel\")] float4 main";
    let constant =
        &*format!("[vk::constant_id(#)] const int N = 1; {buffer} {compute} {{ b[0] = N; }}");
    let threads = &*format!(
        "[vk::constant_id(#)] const int N = 1; {buffer} [shader(\"compute\")] [numthreads(N, 1, 1)] void main() {{ b[0] = 1; }}"
    );
    let group = &*format!(
        "{buffer} [shader(\"compute\")] [numthreads(1, #, 1)] void main() {{ b[0] = 1; }}"
    );
    let target = &*format!("{pixel}(float4 at : SV_Position) : SV_Target# {{ return at; }}");
    let chosen = "struct C { [vk::location(#)] float4 c : TINT; }; [shader(\"pixel\")] C main() { return { 1 }; }";
    let varying =
        &*format!("{pixel}([[vk::location(#)]] float4 c : TINT) : SV_Target {{ return c; }}");
    let vertex = "[shader(\"vertex\")] float4 main([[vk::location(#)]] float4 p : PLACE) : SV_Position { return p; }";
    let binding = &*format!("[vk::binding(#, 0)] {buffer} {compute} {{ b[0] = 1; }}");
    let set = &*format!("[vk::binding(0, #)] {buffer} {compute} {{ b[0] = 1; }}");
    // The counter has the binding after the one of the elements.
    let counter = &*format!(
        "[vk::binding(#, 0)] AppendStructuredBuffer<float> b; {compute} {{ b.Append(1); }}"
    );
    let input = &*format!(
        "[vk::input_attachment_index(#)] SubpassInput<float4> s; {pixel}() : SV_Target {{ return s.SubpassLoad(); }}"
    );
    let cases = [
        (Lang::Glsl, Stage::Compute, constant, 2147483647),
        (Lang::Glsl, Stage::Compute, threads, 2147483647),
        (Lang::Glsl, Stage::Compute, group, 2147483647),
        (Lang::Glsl, Stage::Fragment, target, 31),
        (Lang::Glsl, Stage::Fragment, chosen, 31),
        (Lang::Glsl, Stage::Fragment, varying, 4094),
        (Lang::Glsl, Stage::Vertex, vertex, 4094),
        (Lang::Glsl, Stage::Compute, binding, 65534),
        (Lang::Glsl, Stage::Compute, set, 62),
        (Lang::Glsl, Stage::Compute, counter, 65533),
        (Lang::Glsl, Stage::Fragment, input, 254),
        (Lang::Metal, Stage::Compute, constant, 65535),
        (Lang::Metal, Stage::Fragment, target, 7),
        (Lang::Metal, Stage::Vertex, vertex, 30),
        (Lang::Wgsl, Stage::Compute, constant, 65535),
        (Lang::Wgsl, Stage::Compute, threads, 65535),
    ];
    for (lang, stage, source, last) in cases {
        for n in [last, last + 1, u32::MAX - 1] {
            let source = source.replace('#', &n.to_string());
            let request = request_for("m.slang", &[("main", stage)], &[lang]);
            let a = session(&[("m.slang", &source)]).compile(&request);
            let codes: Vec<&str> = a.messages.iter().map(|m| &*m.code).collect();
            let is_last = n == last;
            assert_eq!(
                codes.contains(&"E55204"),
                !is_last,
                "{source}\n{}",
                pages(&a)
            );
            assert_eq!(a.status == Status::Ok, is_last, "{source}\n{}", pages(&a));
        }
    }
}

/// Two stages often share a struct, and the second one need not read what only the hardware gets from the first one.
#[test]
fn a_struct_can_hold_what_the_next_stage_does_not_have() {
    let source = "struct V { float4 at : SV_Position; float cut : SV_ClipDistance; float far : SV_CullDistance; float4 tint : TINT; }
[noinline] float4 shade(V v) { return v.tint * 2; }
[shader(\"pixel\")] float4 main(V v) : SV_Target { V w = v; w.tint.x = 1; return shade(w); }";
    let main = [("main", Stage::Fragment)];
    for lang in [Lang::Metal, Lang::Wgsl] {
        let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &[lang]));
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    }
    // Who reads such a value gets an error and no number that means nothing.
    let source = source.replace("v.tint * 2", "v.tint * v.cut");
    for lang in [Lang::Metal, Lang::Wgsl] {
        let a = session(&[("m.slang", &source)]).compile(&request_for("m.slang", &main, &[lang]));
        let codes: Vec<&str> = a.messages.iter().map(|m| &*m.code).collect();
        assert_eq!(codes, ["E55202"], "{}", pages(&a));
    }
}

/// A handle is a number, and the array that it counts in has the type of the resource.
#[test]
fn handles_name_subpass_inputs() {
    let source = "uniform SubpassInput<float4>.Handle a;
[shader(\"fragment\")] float4 main(uint i : ID) : SV_Target
{ SubpassInput<float4> b = ResourceDescriptorHeap[i]; return a.SubpassLoad() + b.SubpassLoad(); }";
    let entries = [("main", Stage::Fragment)];
    let langs = [Lang::Hlsl, Lang::Glsl];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &entries, &langs));
    let hlsl = code_of(&a, 0);
    let from_heap = "SubpassInput<float4>(ResourceDescriptorHeap[";
    assert_eq!(hlsl.matches(from_heap).count(), 2, "{hlsl}");
    let refused = a.messages.iter().find(|m| m.code.as_str() == "S0001");
    assert_eq!(refused.unwrap().targets[..], [1]);
}

/// Without this, every call copies all of the array out of the buffer.
#[test]
fn a_method_reads_one_element_of_an_array_in_a_buffer() {
    let source = "struct Scene { float weights[64]; float weight(int i) { return weights[i]; } }
ConstantBuffer<Scene> scene;
RWStructuredBuffer<float> o;
[numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID) { o[i.x] = scene.weight(i.y); }";
    let langs = LANGS.map(|(lang, _)| lang);
    let request = request_for("m.slang", &[("main", Stage::Compute)], &langs);
    let answer = session(&[("m.slang", source)]).compile(&request);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    for (i, lang) in langs.iter().enumerate() {
        let code = code_of(&answer, i);
        let copies = ["for(", "loop", "OpLoopMerge", " phi "];
        assert!(!copies.iter().any(|c| code.contains(c)), "{lang:?}: {code}");
    }
}

/// A device can have only one of the two extensions, and the host that names one of them knows its devices.
#[test]
fn partitions_use_the_extension_that_the_host_promises() {
    let source = "RWStructuredBuffer<uint4> o;
[numthreads(4, 1, 1)] void main(uint3 i : SV_DispatchThreadID) { o[i.x] = WaveMatch(i.x / 2); }";
    let extension = |names: &[&str]| {
        let mut r = request_for("m.slang", &[("main", Stage::Compute)], &[Lang::Spirv]);
        let Target::Code(t) = &mut r.targets[0] else {
            unreachable!()
        };
        t.capabilities
            .extend(names.iter().map(|n| Cap::find(n).unwrap()));
        let a = session(&[("m.slang", source)]).compile(&r);
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        let code = code_of(&a, 0);
        let line = code.lines().find(|l| l.contains("partitioned"));
        line.unwrap().trim().to_string()
    };
    let more = ["spvGroupNonUniformBallot", "spvGroupNonUniformArithmetic"];
    for (partitions, vendor) in [
        ("spvGroupNonUniformPartitionedEXT", "EXT"),
        ("spvGroupNonUniformPartitionedNV", "NV"),
    ] {
        assert_eq!(
            extension(&[more[0], more[1], partitions]),
            format!("OpExtension \"SPV_{vendor}_shader_subgroup_partitioned\"")
        );
    }
    assert!(extension(&[]).contains("SPV_EXT_"));
}

/// The host decides how far apart the descriptors in a heap are, or lets the device tell their sizes.
#[test]
fn descriptors_in_heaps_have_the_strides_that_the_host_asks_for() {
    let source = "RWStructuredBuffer<float4> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID)
{
    Texture2D<float4> t = ResourceDescriptorHeap[i.x];
    StructuredBuffer<float4> b = ResourceDescriptorHeap[i.y];
    o[0] = b[0] + t.SampleLevel(SamplerDescriptorHeap[i.z], float2(0), 0);
}";
    let main = [("main", Stage::Compute)];
    let code = |resource, sampler| {
        let mut r = request_for("m.slang", &main, &[Lang::Spirv]);
        let Target::Code(t) = &mut r.targets[0] else {
            unreachable!()
        };
        t.capabilities
            .push(Cap::find("spvDescriptorHeapEXT").unwrap());
        t.heap_strides = HeapStrides { resource, sampler };
        let a = session(&[("m.slang", source)]).compile(&r);
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        code_of(&a, 0)
    };
    let sizes = code(HeapStride::Size, HeapStride::Size);
    assert_eq!(sizes.matches("ArrayStrideIdEXT").count(), 3, "{sizes}");
    assert_eq!(sizes.matches("OpConstantSizeOfEXT").count(), 3, "{sizes}");

    let given = code(HeapStride::Bytes(32), HeapStride::Bytes(64));
    assert_eq!(given.matches("ArrayStride 32").count(), 2, "{given}");
    assert_eq!(given.matches("ArrayStride 64").count(), 1, "{given}");
    assert!(!given.contains("SizeOfEXT"), "{given}");

    // Images and buffers have the same stride, and samplers have their own.
    let largest = code(HeapStride::Largest, HeapStride::Largest);
    let line = largest
        .lines()
        .find(|l| l.contains("SpecConstantOp %uint Select"));
    let id = line.unwrap().trim().split(' ').next().unwrap();
    let uses = largest.matches(&format!("ArrayStrideIdEXT {id}\n")).count();
    assert_eq!(uses, 2, "{largest}");
    assert_eq!(largest.matches("ArrayStrideIdEXT").count(), 3, "{largest}");
}

#[test]
fn hits_that_a_shader_keeps() {
    check(
        "hit_objects",
        &[
            ("start", Stage::RayGeneration),
            ("choose", Stage::RayGeneration),
            ("bounce", Stage::ClosestHit),
        ],
    );
    check(
        "hit_objects_of_one_vendor",
        &[
            ("known", Stage::RayGeneration),
            ("moving", Stage::RayGeneration),
        ],
    );
}

/// Direct3D wants the type of a query to say that it can meet micromaps, and only later versions of the type can.
#[test]
fn micromaps_belong_to_the_type_of_a_query() {
    let compile_for = |lang: Lang, of_type: &str, of_ray: &str, version: (u8, u8)| {
        let source = format!(
            "RaytracingAccelerationStructure scene;
[shader(\"fragment\")] float4 main() : SV_Target
{{
    RayQuery<{of_type}> query;
    RayDesc ray = {{ float3(0), 0, float3(1), 1 }};
    query.TraceRayInline(scene, {of_ray}, 255, ray);
    return query.CommittedRayT();
}}"
        );
        let mut r = request_for("m.slang", &[("main", Stage::Fragment)], &[lang]);
        let Target::Code(t) = &mut r.targets[0] else {
            unreachable!()
        };
        t.layout.platform.version = version;
        session(&[("m.slang", source.as_str())]).compile(&r)
    };
    let compile =
        |of_type: &str, of_ray: &str, version| compile_for(Lang::Hlsl, of_type, of_ray, version);
    let flag = "RAY_FLAG_FORCE_OMM_2_STATE";
    let code = code_of(&compile(flag, "0", (6, 9)), 0);
    let ty = "RayQuery<1024U, RAYQUERY_FLAG_ALLOW_OPACITY_MICROMAPS> query_0;";
    assert!(code.contains(ty), "{code}");
    let too_old = "a ray query with opacity micromaps needs shader model 6.9";
    let said = pages(&compile(flag, "0", (6, 8)));
    assert!(said.contains(too_old), "{said}");
    let said = pages(&compile("RAY_FLAG_NONE", flag, (6, 9)));
    let what = "for a query whose type does not have it";
    assert!(said.contains(what), "{said}");

    // DXIL has the numbers of both flags, and another operation where the second one is set.
    let code = code_of(&compile_for(Lang::Dxil, flag, "0", (0, 0)), 0);
    let query = "@dx.op.allocateRayQuery2(i32 258, i32 1024, i32 1)";
    assert!(code.contains(query), "{code}");
    assert!(code.contains(r#"!{!"ps", i32 6, i32 9}"#), "{code}");
    let said = pages(&compile_for(Lang::Dxil, flag, "0", (6, 8)));
    assert!(said.contains(too_old), "{said}");
    let said = pages(&compile_for(Lang::Dxil, "RAY_FLAG_NONE", flag, (6, 9)));
    let what = "for a query whose type does not have it in DXIL";
    assert!(said.contains(what), "{said}");
}

/// Direct3D has hit objects from two sides, and the ones of the language come with its version.
#[test]
fn hit_objects_need_a_shader_model_or_a_vendor() {
    let source = "RWStructuredBuffer<uint> results;
[shader(\"raygeneration\")] void main()
{
    HitObject hit = HitObject::MakeNop();
    float payload = 1;
    HitObject::Invoke(hit, payload);
    results[0] = hit.IsNop();
}";
    let compile = |profile: &str, capability: Option<&str>| {
        let entries = [("main", Stage::RayGeneration)];
        let mut r = request_for("m.slang", &entries, &[Lang::Hlsl]);
        let Target::Code(t) = &mut r.targets[0] else {
            unreachable!()
        };
        t.profile = Profile::named(profile);
        t.capabilities
            .extend(capability.map(|c| Cap::find(c).unwrap()));
        session(&[("m.slang", source)]).compile(&r)
    };
    let code = code_of(&compile("sm_6_9", None), 0);
    assert!(code.contains("dx::HitObject::MakeNop()"), "{code}");
    let said = pages(&compile("sm_6_5", None));
    assert!(said.contains("needs 'sm_6_9'"), "{said}");
    let said = pages(&compile("sm_6_9", Some("hlsl_nvapi")));
    assert!(said.contains("E41400"), "{said}");
}

/// Their descriptors are addresses, whose size every device agrees on.
#[test]
fn acceleration_structures_in_a_heap_are_8_bytes_apart() {
    let source = "RWStructuredBuffer<float> results;
[shader(\"raygeneration\")] void main(uniform DescriptorHandle<RaytracingAccelerationStructure> scene)
{
    float payload = 1;
    TraceRay(scene, RAY_FLAG_NONE, 0xff, 0, 0, 0, { float3(0), 0, float3(1), 1 }, payload);
    results[0] = payload;
}";
    let compile = |stride| {
        let entries = [("main", Stage::RayGeneration)];
        let mut r = request_for("m.slang", &entries, &[Lang::Spirv]);
        let Target::Code(t) = &mut r.targets[0] else {
            unreachable!()
        };
        t.capabilities
            .push(Cap::find("spvDescriptorHeapEXT").unwrap());
        t.heap_strides.resource = stride;
        session(&[("m.slang", source)]).compile(&r)
    };
    for (stride, bytes) in [
        (HeapStride::Size, 8),
        (HeapStride::Largest, 8),
        (HeapStride::Bytes(32), 32),
    ] {
        let code = code_of(&compile(stride), 0);
        let said = format!("ArrayStride {bytes}\n");
        assert_eq!(code.matches(&said).count(), 1, "{code}");
    }
    let said = pages(&compile(HeapStride::Bytes(4)));
    assert_eq!(said.matches("E57005").count(), 1, "{said}");
}

#[test]
fn values_of_interfaces_hold_resources_only_where_variables_can() {
    let source = "interface IColor { float4 get(); }
struct Image : IColor { Texture2D t; float4 get() { return t.Load(int3(0)); } }
struct Plain : IColor { float4 c; float4 get() { return c; } }
Texture2D image;
RWStructuredBuffer<float4> b;
IColor pick(uint i) { if (i == 0) return Image(image); return Plain(1); }
[numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID) { b[0] = pick(i.x).get(); }";
    let main = [("main", Stage::Compute)];
    let langs = [Lang::Metal, Lang::Hlsl];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &langs));
    assert_eq!(a.outputs[0].status, Status::Ok);
    assert_eq!(a.outputs[1].status, Status::Failed);
    let refused = a.messages.iter().find(|m| m.code.as_str() == "E41014");
    assert_eq!(refused.unwrap().targets[..], [1]);
}

/// A call for which only one type is possible at its place costs nothing, and the report names only the others.
#[test]
fn calls_choose_only_where_several_types_are_possible() {
    let source = "interface IShape { float area(); }
struct Box : IShape { float2 s; float area() { return s.x * s.y; } }
struct Disc : IShape { float r; float area() { return 3 * r * r; } }
float of(IShape s) { return s.area(); }
IShape pick(uint i) { if (i == 0) return Disc(2); return Box(float2(2, 3)); }
RWStructuredBuffer<float> b;
[numthreads(1, 1, 1)] void known(uint3 i : SV_DispatchThreadID) { b[0] = of(Box(b[1])); }
[numthreads(1, 1, 1)] void chosen(uint3 i : SV_DispatchThreadID) { b[0] = pick(i.x).area(); }";
    let report = |entry| {
        let entries = [(entry, Stage::Compute)];
        let mut r = request_for("m.slang", &entries, &[Lang::Metal]);
        r.report_sites = true;
        session(&[("m.slang", source)]).compile(&r)
    };
    let known = report("known");
    assert!(known.messages.is_empty(), "{}", pages(&known));
    let code = code_of(&known, 0);
    assert!(!code.contains("switch") && !code.contains("if ("), "{code}");
    let chosen = report("chosen");
    let codes: Vec<&str> = chosen.messages.iter().map(|m| m.code.as_str()).collect();
    assert_eq!(codes, ["E50102"], "{}", pages(&chosen));
    assert!(pages(&chosen).contains("'Box, Disc'"), "{}", pages(&chosen));
}

/// A method with type parameters of its own is made once more for each argument, so the report has to name the arguments.
#[test]
fn the_report_of_choices_names_the_type_arguments() {
    let source = "interface IScale { T by<T : __BuiltinFloatingPointType>(T x); }
struct One : IScale { T by<T : __BuiltinFloatingPointType>(T x) { return x; } }
struct Two : IScale { T by<T : __BuiltinFloatingPointType>(T x) { return x + x; } }
IScale pick(uint i) { if (i == 0) return One(); return Two(); }
RWStructuredBuffer<float> b;
[numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID) { b[0] = pick(i.x).by(b[1]); }";
    let mut r = request_for("m.slang", &[("main", Stage::Compute)], &[Lang::Hlsl]);
    r.report_sites = true;
    let a = session(&[("m.slang", source)]).compile(&r);
    let codes: Vec<&str> = a.messages.iter().map(|m| m.code.as_str()).collect();
    assert_eq!(codes, ["E50103"], "{}", pages(&a));
    let page = pages(&a);
    assert!(
        page.contains("'One, Two'") && page.contains("'float'"),
        "{page}"
    );
}

/// Each of these programs asks for more types without an end.
#[test]
fn types_that_lead_to_new_ones_through_interfaces_are_reported() {
    let sources = [
        "struct S<T> : IFoo { T t; IFoo next() { return S<S<T> >(); } }",
        "struct S<let N : int> : IFoo { int t; IFoo next() { return S<N + 1>(); } }",
    ];
    for (source, first) in sources.iter().zip(["S<int>", "S<1>"]) {
        let source = format!(
            "interface IFoo {{ IFoo next(); }}
{source}
[numthreads(1, 1, 1)] void main() {{ IFoo f = {first}(); f = f.next(); }}"
        );
        let request = request_for("m.slang", &[("main", Stage::Compute)], &[Lang::Metal]);
        let answer = session(&[("m.slang", &source)]).compile(&request);
        let codes: Vec<&str> = answer.messages.iter().map(|m| m.code.as_str()).collect();
        assert_eq!(codes, ["E55207"], "{}", pages(&answer));
    }
}

/// Counting every path to a type inside of the last one would take longer than anybody waits.
#[test]
fn a_type_that_is_inside_of_another_very_often_is_looked_at_once() {
    let mut source = String::from("#language slang 2026\nstruct S0 { Texture2D t; }\n");
    for i in 1..60 {
        source += &format!("struct S{i} {{ S{0} a; S{0} b; }}\n", i - 1);
    }
    source += "dyn interface IFoo { int get(); }
struct Last : IFoo { S59 s; int get() { return 1; } }";
    let answer = session(&[("m.slang", &source)]).compile(&request("m.slang"));
    let codes: Vec<&str> = answer.messages.iter().map(|m| m.code.as_str()).collect();
    assert_eq!(codes, ["E33080"], "{}", pages(&answer));
}

const DOUBLE: &str = "RWStructuredBuffer<double> b;\n[numthreads(1, 1, 1)] void main() { b[0] *= 2; }\n[numthreads(1, 1, 1)] void other() { b[1] = 0; }";

#[test]
fn a_target_that_fails_does_not_hide_the_others() {
    let main = [("main", Stage::Compute)];
    let mut s = session(&[("m.slang", DOUBLE)]);
    let a = s.compile(&request_for(
        "m.slang",
        &main,
        &[Lang::Metal, Lang::Spirv, Lang::Wgsl],
    ));
    assert_eq!(a.status, Status::Failed);
    let each: Vec<_> = a.outputs.iter().map(|o| (o.status, o.code.len())).collect();
    assert_eq!(
        each,
        [(Status::Failed, 0), (Status::Ok, 1), (Status::Failed, 0)]
    );
    let targets: Vec<&[u32]> = a.messages.iter().map(|m| &m.targets[..]).collect();
    assert_eq!(targets, [&[0][..], &[2]], "{}", pages(&a));
    assert!(a.messages[0].page.contains("only for metal"));
}

#[test]
fn what_holds_for_all_targets_is_said_once() {
    let source = "RWStructuredBuffer<int> b;\n[numthreads(1, 1, 1)] void main() { int a[3]; a[0] = 1; b[0] = a[0] / 0; }";
    let main = [("main", Stage::Compute)];
    let langs = [Lang::Metal, Lang::Wgsl];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &langs));
    for m in a.messages.iter() {
        assert!(m.targets.is_empty(), "{}", m.page);
    }
}

#[test]
fn entry_points_can_be_written_one_by_one() {
    let entries = [("main", Stage::Compute), ("other", Stage::Compute)];
    let mut s = session(&[("m.slang", DOUBLE)]);
    let mut r = request_for("m.slang", &entries, &[Lang::Hlsl, Lang::Hlsl]);
    let Target::Code(t) = &mut r.targets[1] else {
        unreachable!()
    };
    t.separate = true;
    let a = s.compile(&r);
    let has = |target: usize, i: usize| match &a.outputs[target].code[i] {
        Code::Text(t) => [t.contains("void main("), t.contains("void other(")],
        _ => unreachable!(),
    };
    assert_eq!(a.outputs[0].code.len(), 1);
    assert_eq!(has(0, 0), [true, true]);
    assert_eq!([has(1, 0), has(1, 1)], [[true, false], [false, true]]);
}

#[test]
fn a_target_in_small_pieces_gives_the_same_code() {
    let source = include_str!("targets/particles.slang");
    let langs = [Lang::Spirv, Lang::Metal, Lang::Wgsl];
    let request = request_for("m.slang", &[("step_main", Stage::Compute)], &langs);
    let whole = session(&[("m.slang", source)]).compile(&request);
    let mut pieces = request.clone();
    pieces.limits = Limits {
        work_per_call: Some(100),
        ..Limits::default()
    };
    let mut s = session(&[("m.slang", source)]);
    let mut calls = 0;
    let last = loop {
        let a = s.compile(&pieces);
        calls += 1;
        assert!(calls < 10_000, "the request does not come to an end");
        if a.status != Status::Paused {
            break a;
        }
    };
    let code =
        |a: &Answer| -> Vec<List<Code>> { a.outputs.iter().map(|o| o.code.clone()).collect() };
    assert!(calls > 1);
    assert_eq!(code(&last), code(&whole));
}

#[test]
fn the_same_request_gives_the_same_bytes_after_others() {
    let surface = include_str!("targets/surface.slang");
    let files = [("m.slang", surface), ("d.slang", DOUBLE)];
    let request = request_for(
        "m.slang",
        &[("fragment_main", Stage::Fragment)],
        &[Lang::Spirv],
    );
    let other = request_for("d.slang", &[("main", Stage::Compute)], &[Lang::Spirv]);
    let fresh = session(&files).compile(&request);
    let mut used = session(&files);
    used.compile(&other);
    used.compile(&request);
    used.compile(&other);
    assert_eq!(
        used.compile(&request).outputs[0].code,
        fresh.outputs[0].code
    );
}

/// The library is read when a program needs it, so a session knows more of it after every request.
#[test]
fn what_other_entry_points_need_does_not_change_the_code() {
    let source = "
        Texture2D<float4> color; SamplerState smooth;
        RWStructuredBuffer<float> numbers;
        float4 paint(float2 uv : UV) : SV_Target
        {
            return color.Sample(smooth, uv) * float4(sin(uv), 1.5, 1);
        }
        [numthreads(4, 1, 1)] void count(uint3 id : SV_DispatchThreadID)
        {
            float2x2 turn = { 0, 1, -1, 0 };
            numbers[id.x] = dot(mul(turn, float2(id.xy)), normalize(float2(1, 2)));
        }";
    let request = |entry| request_for("m.slang", &[entry], &LANGS.map(|l| l.0));
    let paint = request(("paint", Stage::Fragment));
    let count = request(("count", Stage::Compute));
    let code = |a: Answer| -> Vec<String> {
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        (0..LANGS.len()).map(|i| code_of(&a, i)).collect()
    };
    let mut used = session(&[("m.slang", source)]);
    for r in [&paint, &count, &paint] {
        let alone = session(&[("m.slang", source)]).compile(r);
        assert_eq!(code(used.compile(r)), code(alone));
    }
}

/// The numbers that the code returns, in its order.
fn returned(code: &str) -> Vec<&str> {
    let numbers = code
        .split("return ")
        .skip(1)
        .filter_map(|r| r.split(';').next());
    numbers.collect()
}

#[test]
fn each_target_gets_its_own_case() {
    let source = "RWStructuredBuffer<int> b;
        int kind() { __target_switch { case hlsl: return 1; case spirv: return 2; default: return 3; } }
        [numthreads(1, 1, 1)] void main() { b[0] = kind(); }";
    let main = [("main", Stage::Compute)];
    let langs = [Lang::Hlsl, Lang::Glsl, Lang::Hlsl];
    let a = session(&[("m.slang", source)]).compile(&request_for("m.slang", &main, &langs));
    let numbers: Vec<_> = (0..3).map(|i| code_of(&a, i)).collect();
    let numbers: Vec<_> = numbers.iter().map(|c| returned(c)).collect();
    assert_eq!(numbers, [["1L"], ["3"], ["1L"]], "{}", pages(&a));
}

#[test]
fn functions_are_copied_for_each_stage_only_when_they_depend_on_it() {
    let source = "int stage() { __stage_switch { case vertex: return 1; case fragment: return 2; default: return 3; } }
        int more() { return stage() + 10; }
        int same(int x) { return x * 5; }
        [shader(\"vertex\")] float4 v(int i : I) : SV_Position { return float(more() + same(i)); }
        [shader(\"fragment\")] float4 f(nointerpolation int i : I) : SV_Target { return float(more() + same(i)); }
        [shader(\"vertex\")] float4 w(int i : I) : SV_Position { return float(more() - same(i)); }";
    let mut r = request_for("m.slang", &[], &[Lang::Hlsl]);
    r.complete = true;
    let a = session(&[("m.slang", source)]).compile(&r);
    let code = code_of(&a, 0);
    let count = |part: &str| code.matches(part).count();
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    assert_eq!(
        [
            count("return 1L;"),
            count("return 2L;"),
            count("return 3L;")
        ],
        [1, 1, 0],
        "{code}"
    );
    assert_eq!([count(" + 10U"), count(" * 5U")], [2, 1], "{code}");
}

/// Only the fragment shader makes a `Late`, so the vertex shader is finished when the type is found.
#[test]
fn methods_that_depend_on_the_stage_are_called_through_interfaces() {
    let source = "interface IStage { int number(); }
        struct Early : IStage { int x; int number() { return x * 5; } }
        struct Late : IStage { int x; int number() { __stage_switch { case vertex: return 1; case fragment: return 2; default: return 3; } } }
        RWStructuredBuffer<IStage> all;
        int of(uint i) { return all[i].number(); }
        [shader(\"vertex\")] float4 v(uint i : I) : SV_Position { all[0] = Early(4); return float(of(i)); }
        [shader(\"fragment\")] float4 f(nointerpolation uint i : I) : SV_Target { all[1] = Late(4); return float(of(i)); }";
    let mut r = request_for("m.slang", &[], &[Lang::Hlsl]);
    r.complete = true;
    let a = session(&[("m.slang", source)]).compile(&r);
    let code = code_of(&a, 0);
    let count = |part: &str| code.matches(part).count();
    assert!(a.messages.is_empty(), "{}", pages(&a));
    let versions = ["return 1L;", "return 2L;", "return 3L;"].map(count);
    assert_eq!(versions, [1, 1, 0], "{code}");
    // Each shader chooses between both types, and both use the same function for the one that does not depend on the stage.
    assert_eq!([count("switch"), count(" * 5U")], [2, 1], "{code}");
}

#[test]
fn a_target_without_a_case_is_refused() {
    let source = "RWStructuredBuffer<int> b;
        int kind() { __target_switch { case hlsl: return 1; case _sm_6_6: return 2; case spirv_1_6: return 3; } }
        [numthreads(1, 1, 1)] void main() { b[0] = kind(); }";
    let main = [("main", Stage::Compute)];
    let langs = [Lang::Metal, Lang::Spirv, Lang::Hlsl];
    let mut r = request_for("m.slang", &main, &langs);
    for (ignore, metal) in [(false, "E36107"), (true, "E41009")] {
        r.ignore_capabilities = ignore;
        let a = session(&[("m.slang", source)]).compile(&r);
        let mut found = codes_with_targets(&a);
        found.sort_by_key(|f| f.1);
        assert_eq!(
            found,
            [(metal, &[0][..]), ("E41011", &[1])],
            "{}",
            pages(&a)
        );
        assert_eq!(a.outputs[2].status, Status::Ok);
    }
}

/// Upstream does not see at the first use what a generic function needs that is declared after it.
#[test]
fn needs_that_upstream_overlooks_do_not_stop_a_program() {
    let after = |more: &str| {
        format!(
            "RWStructuredBuffer<float> o;
            [numthreads(1, 1, 1)] void go() {{ o[0] = Box<int>.one(2){more}; }}
            struct Box<T> {{ [require(hlsl)] static float one(float b) {{ return b; }} }}"
        )
    };
    let r = request_for("m.slang", &[("go", Stage::Compute)], &[Lang::Metal]);
    let compile = |more: &str| session(&[("m.slang", after(more))]).compile(&r);
    let once = compile("");
    assert_eq!(once.status, Status::Ok, "{}", pages(&once));
    assert_eq!(codes(&once), ["E36107"], "{}", pages(&once));
    assert!(code_of(&once, 0).contains("[[kernel]] void go("));
    let twice = compile(" + Box<int>.one(3)");
    assert_eq!(twice.status, Status::Failed, "{}", pages(&twice));
    assert_eq!(codes(&twice), ["E36107"], "{}", pages(&twice));
}

#[test]
fn samples_that_a_target_cannot_write_are_refused() {
    let source = "RWTexture2DMS<uint> image;
        [numthreads(1, 1, 1)] void write(uint3 id : SV_DispatchThreadID) { image[id.xy, 1] = 2; }
        [numthreads(1, 1, 1)] void add(uint3 id : SV_DispatchThreadID) { InterlockedAdd(image[id.xy, 1], 2); }";
    let langs = [Lang::Spirv, Lang::Metal, Lang::Hlsl];
    let refused = |name| {
        let request = request_for("m.slang", &[(name, Stage::Compute)], &langs);
        let a = session(&[("m.slang", source)]).compile(&request);
        let errors = a.messages.iter().filter(|m| m.code.as_str() != "E39019");
        let errors = errors.map(|m| (m.code.to_string(), m.targets.to_vec(), m.place.line));
        errors.collect::<Vec<_>>()
    };
    // Metal has no way to name the sample, so its code would write to all of them.
    assert_eq!(refused("write"), [("E41404".to_string(), vec![1], 2)]);
    let at = |target| ("E55204".to_string(), vec![target], 3);
    assert_eq!(refused("add"), [at(1), at(2)]);
}

fn codes_with_targets(a: &Answer) -> Vec<(&str, &[u32])> {
    let all = a.messages.iter();
    all.map(|m| (m.code.as_str(), &m.targets[..])).collect()
}

/// The messages for one entry point of a source and one target.
fn needs(
    source: &str,
    entry: (&str, Stage),
    lang: Lang,
    change: impl Fn(&mut CodeTarget),
) -> Answer {
    let mut r = request_for("m.slang", &[entry], &[lang]);
    let Target::Code(t) = &mut r.targets[0] else {
        unreachable!()
    };
    change(t);
    session(&[("m.slang", source)]).compile(&r)
}

#[test]
fn an_entry_point_runs_only_where_its_code_does() {
    let source = "RWStructuredBuffer<int> b;
        [require(hlsl)] int one() { return 1; }
        int two() { return one() + 1; }
        void stop() { discard; }
        interface I { int get(); }
        [require(metal)] struct M : I { int get() { return 1; } }
        [numthreads(1, 1, 1)] void main() { b[0] = two(); }
        [numthreads(1, 1, 1)] void stops() { stop(); }
        [numthreads(1, 1, 1)] void generic<T : I>() { b[0] = T().get(); }
        [numthreads(1, 1, 1)] void demands() { if (b[0] > 0) deep(); }
        void deep() { __requireCapability(hlsl); }";
    let codes = |entry, lang| {
        let a = needs(source, (entry, Stage::Compute), lang, |_| {});
        let codes: Vec<String> = a.messages.iter().map(|m| m.code.to_string()).collect();
        assert_eq!(codes.is_empty(), a.status == Status::Ok, "{}", pages(&a));
        codes.join(" ")
    };
    assert_eq!(codes("main", Lang::Hlsl), "");
    assert_eq!(codes("main", Lang::Spirv), "E36107");
    assert_eq!(codes("stops", Lang::Hlsl), "E36107");
    assert_eq!(codes("generic<M>", Lang::Metal), "");
    assert_eq!(codes("generic<M>", Lang::Hlsl), "E36107");
    assert_eq!(codes("demands", Lang::Hlsl), "");
    assert_eq!(codes("demands", Lang::Metal), "E36107");
}

/// What the program gives for a derivative counts only where the derivative is asked for.
#[test]
fn a_given_derivative_runs_only_where_it_says() {
    let source = "RWStructuredBuffer<float> b;
        [require(spirv)] void back(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, d); }
        [Differentiable] [BackwardDerivative(back)] float f(float x) { return x * x; }
        [numthreads(1, 1, 1)] void main() { var p = diffPair(b[0]); bwd_diff(f)(p, 1.0); b[0] = p.d; }
        [numthreads(1, 1, 1)] void forward() { b[0] = fwd_diff(f)(diffPair(b[0], 1.0)).d; }
        [numthreads(1, 1, 1)] void plain() { b[0] = f(b[0]); }";
    for (entry, lang, code) in [
        ("main", Lang::Hlsl, "E36107"),
        ("main", Lang::Spirv, ""),
        ("forward", Lang::Hlsl, ""),
        ("plain", Lang::Hlsl, ""),
    ] {
        let a = needs(source, (entry, Stage::Compute), lang, |_| {});
        let codes: Vec<String> = a.messages.iter().map(|m| m.code.to_string()).collect();
        assert_eq!(codes.join(" "), code, "{}", pages(&a));
    }
}

#[test]
fn a_function_of_the_library_runs_only_where_it_is_declared_to() {
    let source = "RWStructuredBuffer<float> b;
        groupshared uint n;
        [numthreads(1, 1, 1)] void cuts() { clip(b[0]); }
        float4 picture() : SV_Target { clip(b[0]); return 1; }
        [numthreads(1, 1, 1)] void counts() { InterlockedAdd(n, 1); b[0] = n; }";
    let pages_of = |entry, stage, lang| {
        let a = needs(source, (entry, stage), lang, |_| {});
        assert_eq!(a.messages.is_empty(), a.status == Status::Ok);
        pages(&a)
    };
    let page = pages_of("cuts", Stage::Compute, Lang::Spirv);
    assert!(page.starts_with("error[E36107]"), "{page}");
    assert!(page.contains("'clip' is used here"), "{page}");
    assert_eq!(pages_of("picture", Stage::Fragment, Lang::Spirv), "");
    for (lang, _) in LANGS {
        let page = pages_of("counts", Stage::Compute, lang);
        let is_refused = page.starts_with("error[E36107]");
        assert_eq!(is_refused, lang == Lang::Wgsl, "{lang:?}: {page}");
    }
}

#[test]
fn a_promised_extension_chooses_the_later_discard() {
    let source = "[shader(\"fragment\")] float4 main(float x : X) : SV_Target { if (x > 0) discard; return x; }";
    let with = |extension: &str| {
        let a = needs(source, ("main", Stage::Fragment), Lang::Spirv, |t| {
            t.layout.platform.version = (1, 4);
            t.profile = Profile::named("spirv_1_4");
            t.capabilities.extend(Cap::find(extension));
        });
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        code_of(&a, 0)
    };
    assert!(with("").contains("OpKill"));
    let code = with("SPV_EXT_demote_to_helper_invocation");
    assert!(code.contains("OpDemoteToHelperInvocation"), "{code}");
    assert!(!code.contains("OpKill"), "{code}");
}

#[test]
fn an_entry_point_has_wide_indices_when_its_code_needs_them() {
    let source = "RWStructuredBuffer<int> b;
        [require(spvShader64BitIndexingEXT)] int far(int64_t i) { return b[i]; }
        [Shader64BitIndexing] [numthreads(1, 1, 1)] void marked() { b[0] = 1; }
        [numthreads(1, 1, 1)] void calls() { b[0] = far(5); }
        [numthreads(1, 1, 1)] void plain() { b[0] = 1; }";
    for (entry, wide) in [("marked", true), ("calls", true), ("plain", false)] {
        let a = needs(source, (entry, Stage::Compute), Lang::Spirv, |_| {});
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
        let code = code_of(&a, 0);
        for word in ["OpCapability", &format!("OpExecutionMode %{entry}")] {
            let line = format!("{word} Shader64BitIndexingEXT");
            assert_eq!(code.contains(&line), wide, "{entry}: {code}");
        }
        let extension = "OpExtension \"SPV_EXT_shader_64bit_indexing\"";
        assert_eq!(code.contains(extension), wide, "{code}");
    }
}

#[test]
fn some_shapes_of_textures_need_more_in_glsl() {
    let source = "TextureCubeArray<float4> cubes; Texture1DArray<float4> lines; Texture2DArray<float4> planes;
        SamplerState s; SamplerComparisonState c; WTexture2D<float4> written;
        [shader(\"fragment\")] float4 cube() : SV_Target { return cubes.SampleLevel(s, float4(1), 0); }
        [shader(\"fragment\")] float4 line() : SV_Target { return lines.SampleCmpLevelZero(c, float2(1), 0); }
        [shader(\"fragment\")] float4 plane() : SV_Target { return planes.SampleCmpLevelZero(c, float3(1), 0); }
        [shader(\"fragment\")] float4 write() : SV_Target { written.Store(uint2(1), float4(1)); return 0; }";
    let with = |entry, lang, profile: &str| {
        let a = needs(source, (entry, Stage::Fragment), lang, |t| {
            t.profile = Profile::named(profile);
        });
        let all = a.messages.iter().map(|m| m.code.to_string());
        (all.collect::<Vec<_>>().join(" "), pages(&a))
    };
    for (entry, missing, enough) in [
        ("cube", "GL_ARB_texture_cube_map_array", "glsl_400"),
        ("plane", "GL_EXT_texture_shadow_lod", ""),
        ("write", "GL_ARB_shader_image_load_store", "glsl_420"),
    ] {
        let (codes, page) = with(entry, Lang::Glsl, "glsl_330");
        assert_eq!(codes, "E41013", "{page}");
        assert!(page.contains(missing), "{page}");
        assert_eq!(with(entry, Lang::Glsl, enough).0, "");
        assert_eq!(with(entry, Lang::Spirv, "spirv_1_0").0, "");
    }
    assert_eq!(with("line", Lang::Glsl, "glsl_330").0, "");
}

#[test]
fn some_system_values_need_more_than_the_stage() {
    let source = "struct Inner { float3 b : SV_Barycentrics; }; struct In { Inner i; };
        [shader(\"fragment\")] float4 main(In i) : SV_Target { return i.i.b.xyzz; }";
    let main = ("main", Stage::Fragment);
    let with = |lang, profile: &str| {
        let a = needs(source, main, lang, |t| t.profile = Profile::named(profile));
        let all = a.messages.iter().map(|m| m.code.to_string());
        (all.collect::<Vec<_>>().join(" "), pages(&a))
    };
    assert_eq!(with(Lang::Spirv, "").0, "");
    let (codes, page) = with(Lang::Spirv, "spirv_1_6");
    assert_eq!(codes, "E41013", "{page}");
    assert!(page.contains("'SV_Barycentrics' is used here"), "{page}");
    assert!(
        page.contains("the capability 'spvFragmentBarycentricKHR'"),
        "{page}"
    );
    assert_eq!(with(Lang::Wgsl, "").0, "E36107");
}

#[test]
fn a_profile_is_a_limit() {
    let source = "RWStructuredBuffer<int> b;
        [require(hlsl, sm_6_6)] [require(spirv, spvGroupNonUniformVote)] int late() { return 1; }
        [shader(\"compute\")] [numthreads(1, 1, 1)] void main() { b[0] = late(); }";
    let main = ("main", Stage::Compute);
    let with = |lang, profile: &str, caps: &[&str]| {
        let a = needs(source, main, lang, |t| {
            t.profile = Profile::named(profile);
            t.capabilities = caps.iter().map(|c| Cap::find(c).unwrap()).collect();
        });
        let all = a.messages.iter().map(|m| m.code.to_string());
        let codes: Vec<String> = all.collect();
        (codes.join(" "), a.status, pages(&a))
    };
    let (codes, status, page) = with(Lang::Hlsl, "sm_6_0", &[]);
    assert_eq!((&codes[..], status), ("E41013", Status::Failed), "{page}");
    assert!(page.contains("the profile 'sm_6_6'"), "{page}");
    assert!(page.contains("'late' is used here"), "{page}");
    let fine = |lang, profile, caps: &[&str]| {
        let (codes, status, page) = with(lang, profile, caps);
        assert_eq!((&codes[..], status), ("", Status::Ok), "{page}");
    };
    // Without a profile the output asks for what the code needs.
    fine(Lang::Hlsl, "", &[]);
    fine(Lang::Hlsl, "sm_6_6", &[]);
    fine(Lang::Hlsl, "cs_6_7", &[]);
    fine(Lang::Spirv, "spirv_1_3", &["spvGroupNonUniformVote"]);
    assert_eq!(with(Lang::Spirv, "spirv_1_3", &[]).0, "E41013");
    // What a profile says about another language is no promise about this one.
    fine(Lang::Spirv, "sm_6_0", &[]);
    fine(Lang::Spirv, "", &["hlsl_2018"]);
    assert_eq!(
        with(Lang::Spirv, "sm_5_0", &["spvInt64Atomics"]).0,
        "E41013"
    );
    // A capability cannot raise the version that somebody has named.
    let (codes, status, page) = with(Lang::Hlsl, "sm_6_0", &["hlsl", "atomic64"]);
    assert_eq!((&codes[..], status), ("E00046", Status::Failed), "{page}");
    assert!(page.contains("choose the profile 'sm_6_6'"), "{page}");
    fine(Lang::Hlsl, "spirv_1_3", &["atomic64"]);
    // The stage in the name of a profile is only what somebody expected.
    let (codes, status, page) = with(Lang::Hlsl, "ps_6_6", &[]);
    assert_eq!((&codes[..], status), ("E36112", Status::Ok), "{page}");
}

/// Without it, a function that only the author of the shader looks at would be missing in a debugger.
#[test]
fn a_function_without_an_effect_stays_for_a_debugger() {
    let source = "RWStructuredBuffer<float> b;
void look(float x) { if (x > 2) return; float y = x * 2; }
[numthreads(1, 1, 1)] void main() { look(b[0]); b[0] = 1; }";
    let main = [("main", Stage::Compute)];
    let texts = [Lines::Lines, Lines::Full].map(|lines| {
        let mut target = CodeTarget::new(Platform::new(Lang::Spirv));
        target.lines = lines;
        let mut request = request_for("m.slang", &main, &[]);
        request.targets.push(Target::Code(target));
        code_of(&session(&[("m.slang", source)]).compile(&request), 0)
    });
    assert_eq!(texts.map(|t| t.contains("OpFunctionCall")), [false, true]);
}

/// A debugger that shows a value leads to the line of the member, not to the start of its struct.
#[test]
fn a_debugger_finds_the_line_of_a_member() {
    let source = "struct Shape {
    float4 fill;

    float edge;
};
ConstantBuffer<Shape> shape;
float4 main() : SV_Target { return shape.fill * shape.edge; }";
    let mut target = CodeTarget::new(Platform::new(Lang::Spirv));
    target.lines = Lines::Full;
    let mut request = request_for("m.slang", &[("main", Stage::Fragment)], &[]);
    request.targets.push(Target::Code(target));
    let code = code_of(&session(&[("m.slang", source)]).compile(&request), 0);
    let members = code.lines().filter(|l| l.contains("DebugTypeMember"));
    let lines: Vec<_> = members
        .map(|l| l.split(' ').rev().nth(4).unwrap())
        .collect();
    assert_eq!(lines, ["%uint_2", "%uint_4"], "{code}");
}

/// The host sets these like any other parameter, although the function only borrows them.
#[test]
fn parameters_that_an_entry_point_only_reads() {
    let source = |word: &str| {
        format!(
            "struct D {{ int a; float4 b[2]; }}
RWStructuredBuffer<float4> o;
[shader(\"compute\")] [numthreads(1, 1, 1)]
void main(uniform {word} D d, uniform {word} int k, {word} Texture2D t, {word} ConstantBuffer<D> c, uint3 id : SV_DispatchThreadID)
{{
    o[0] = d.b[id.x] * k + t.Load(int3(0)) + c.b[1];
}}"
        )
    };
    let langs = LANGS.map(|(lang, _)| lang);
    let request = request_for("m.slang", &[("main", Stage::Compute)], &langs);
    let answers = ["", "__constref"].map(|word| {
        let answer = session(&[("m.slang", source(word))]).compile(&request);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        answer
    });
    for (i, lang) in langs.iter().enumerate() {
        let [copied, borrowed] = answers.each_ref().map(|a| {
            let code = code_of(a, i);
            let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let words = code.split(|c| !is_name(c)).map(String::from);
            let places = words.filter(|w| w.starts_with("entryPointParams") || w == "Binding");
            places.collect::<std::collections::BTreeSet<_>>()
        });
        assert_eq!(copied, borrowed, "{lang:?}");
    }
}

/// The question whether a variable has its first value costs time at each run, so only values that can change are worth it.
#[test]
fn values_that_never_change_do_not_wait_for_their_function() {
    let asks = |value: &str| {
        let source = format!(
            "RWStructuredBuffer<int> o;
cbuffer C {{ int c; }}
static int state = 1;
int square(int n) {{ return n * n; }}
int next(int n) {{ return n + state; }}
int first() {{ static const int x = {value}; return x; }}
[shader(\"compute\")] [numthreads(1, 1, 1)]
void main() {{ state = o[0]; o[1] = first(); }}"
        );
        let request = request_for("m.slang", &[("main", Stage::Compute)], &[Lang::Hlsl]);
        let answer = session(&[("m.slang", source)]).compile(&request);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        code_of(&answer, 0).contains("HasStarted")
    };
    for value in ["square(2)", "square(c)", "max(c, 3) + square(2)"] {
        assert!(!asks(value), "{value}");
    }
    for value in ["next(2)", "state", "o[1]", "square(state)"] {
        assert!(asks(value), "{value}");
    }
}
