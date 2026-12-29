//! Calls the C functions in the way that a host does.

use slag_capi::*;
use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};

/// A struct with zeros and its size, as in `slag_request r = { sizeof r };`.
fn new<T: FromHost>() -> T {
    unsafe {
        let mut t = std::mem::zeroed::<T>();
        (&raw mut t).cast::<usize>().write(size_of::<T>());
        t
    }
}

fn text(t: &str) -> slag_str {
    slag_str {
        data: t.as_ptr().cast(),
        size: t.len(),
    }
}

fn bytes<T>(all: &[T]) -> slag_bytes {
    slag_bytes {
        data: all.as_ptr().cast(),
        size: size_of_val(all),
    }
}

/// Also checks that the text ends with a NUL byte.
fn read<'a>(t: slag_str) -> &'a str {
    let ended = unsafe { CStr::from_ptr(t.data) };
    assert_eq!(ended.count_bytes(), t.size);
    ended.to_str().unwrap()
}

fn list<'a, T>(p: *const T, n: usize) -> &'a [T] {
    match n {
        0 => &[],
        _ => unsafe { std::slice::from_raw_parts(p, n) },
    }
}

struct Session(*mut slag_session);

impl Session {
    fn new() -> Session {
        let mut s = null_mut();
        assert_eq!(unsafe { slag_session_create(null(), &mut s) }, SLAG_OK);
        Session(s)
    }
    fn provide(&self, path: &str, content: &str) {
        let content = bytes(content.as_bytes());
        let status = unsafe { slag_provide_source(self.0, text(path), text(""), content) };
        assert_eq!(status, SLAG_OK);
    }
    fn bytes(&self) -> usize {
        unsafe { slag_session_bytes(self.0) }
    }
    fn checks(&self) -> Vec<u8> {
        let checks = unsafe { slag_session_checks(self.0) };
        unsafe { std::slice::from_raw_parts(checks.data.cast(), checks.size) }.to_vec()
    }
    fn provide_checks(&self, checks: &[u8]) -> slag_status {
        unsafe { slag_provide_checks(self.0, bytes(checks)) }
    }
    fn compile(&self, request: &slag_request) -> Result {
        let mut out = null_mut();
        let status = unsafe { slag_compile(self.0, request, &mut out) };
        assert_eq!(status, unsafe { slag_result_status(out) });
        Result(out)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { slag_session_destroy(self.0) }
    }
}

struct Result(*mut slag_result);

impl Result {
    fn status(&self) -> slag_status {
        unsafe { slag_result_status(self.0) }
    }
    fn messages(&self) -> Vec<slag_message> {
        let one = |i| unsafe { slag_result_message(self.0, i).as_ref() };
        (0..).map_while(one).copied().collect()
    }
    fn first_text(&self) -> &str {
        self.messages().first().map_or("", |m| read(m.text))
    }
    fn code(&self, target: u32, entry: u32) -> &[u8] {
        let code = unsafe { slag_result_code(self.0, target, entry) };
        assert!(!code.data.is_null());
        list(code.data.cast(), code.size)
    }
}

impl Drop for Result {
    fn drop(&mut self) {
        unsafe { slag_result_destroy(self.0) }
    }
}

/// Everything that a request points to.
struct Asked {
    files: Vec<slag_str>,
    modules: Vec<slag_module_desc>,
    targets: Vec<slag_target_desc>,
}

impl Asked {
    fn new(file: &'static str, formats: &[slag_format]) -> Asked {
        let files = vec![text(file)];
        let module = slag_module_desc {
            files: files.as_ptr(),
            file_count: 1,
            ..new()
        };
        let target = |&format| slag_target_desc { format, ..new() };
        Asked {
            files,
            modules: vec![module],
            targets: formats.iter().map(target).collect(),
        }
    }
    fn request(&self) -> slag_request {
        assert_eq!(self.modules[0].files, self.files.as_ptr());
        slag_request {
            modules: self.modules.as_ptr(),
            module_count: self.modules.len(),
            targets: self.targets.as_ptr(),
            target_count: self.targets.len(),
            ..new()
        }
    }
}

const SHADER: &str = r#"
import scale;

struct Material { float4 color; Texture2D<float4> map; };
ParameterBlock<Material> material;
SamplerState smooth;
RWStructuredBuffer<float> output;

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    float4 texel = material.map.SampleLevel(smooth, float2(0.5, 0.5), 0);
    output[id.x] = scaled(material.color[id.x]) + texel.x;
    if (id.x == 0)
        printf("%d threads\n", 4);
}
"#;
const SCALE: &str = "module scale; public float scaled(float x) { return x * 2; }";

#[test]
fn a_host_hears_ahead_of_files_that_may_be_needed() {
    let asked = Asked::new("m.slang", &[SLAG_CHECK_ONLY]);
    let session = Session::new();
    session.provide(
        "m.slang",
        "#include \"a.h\"\n#ifdef B\n#include \"b.h\"\n#endif\n",
    );
    let first = session.compile(&asked.request());
    let missing = |i| unsafe { slag_result_missing(first.0, i).as_ref() };
    let seen = |m: &slag_missing| (read(m.written).to_string(), m.is_guess);
    let all: Vec<_> = (0..).map_while(missing).map(seen).collect();
    assert_eq!(
        all,
        [("a.h".into(), slag_bool(0)), ("b.h".into(), slag_bool(1))]
    );
    session.provide("a.h", "");
    assert_eq!(session.compile(&asked.request()).status(), SLAG_OK);
}

#[test]
fn a_host_provides_what_is_missing_and_gets_code_for_all_targets() {
    let asked = Asked::new("a/main.slang", &[SLAG_SPIRV, SLAG_METAL, SLAG_WGSL]);
    let session = Session::new();
    let first = session.compile(&asked.request());
    assert_eq!(first.status(), SLAG_NEED_SOURCE);
    let missing = unsafe { &*slag_result_missing(first.0, 0) };
    assert_eq!(missing.need, SLAG_NEED_MAIN);
    assert_eq!(read(missing.written), "a/main.slang");
    session.provide("a/main.slang", SHADER);

    let second = session.compile(&asked.request());
    assert_eq!(second.status(), SLAG_NEED_SOURCE);
    let missing = unsafe { &*slag_result_missing(second.0, 0) };
    assert_eq!(missing.need, SLAG_NEED_IMPORT);
    assert_eq!(read(missing.from), "a/main.slang");
    let candidates = list(missing.candidates, missing.candidate_count);
    assert_eq!(read(candidates[0]), "a/scale.slang");
    assert_eq!(missing.is_guess, slag_bool(0));
    assert!(unsafe { slag_result_missing(second.0, 1) }.is_null());
    session.provide("a/scale.slang", SCALE);

    // `printf` has no form in WGSL, which is a mistake for that target only.
    let third = session.compile(&asked.request());
    assert_eq!(third.status(), SLAG_FAILED);
    let of = |t| unsafe { slag_result_target_status(third.0, t) };
    assert_eq!([of(0), of(1), of(2)], [SLAG_OK, SLAG_OK, SLAG_FAILED]);
    assert_eq!(of(3), SLAG_INVALID_ARGUMENT);
    let code = third.code(0, 0);
    assert_eq!(code[..4], 0x0723_0203u32.to_le_bytes());
    assert!(code.as_ptr().cast::<u32>().is_aligned());
    assert!(unsafe { slag_result_code(third.0, 2, 0) }.data.is_null());
    let sources = (0..2).map(|i| read(unsafe { slag_result_source(third.0, i) }));
    assert_eq!(
        sources.collect::<Vec<_>>(),
        ["a/main.slang", "a/scale.slang"]
    );
    assert!(unsafe { slag_result_source(third.0, 2) }.data.is_null());

    session.provide(
        "a/main.slang",
        &SHADER
            .replace("printf", "// printf")
            .replace("if (id.x == 0)", ""),
    );
    let fourth = session.compile(&asked.request());
    assert_eq!(fourth.status(), SLAG_OK, "{}", fourth.first_text());
    // A result does not need its session.
    drop(session);
    let metal = std::str::from_utf8(fourth.code(1, 0)).unwrap();
    assert!(metal.contains("[[kernel]]"), "{metal}");
    assert!(
        std::str::from_utf8(fourth.code(2, 0))
            .unwrap()
            .contains("@compute")
    );
}

/// A host keeps the results in a file, for its next run.
#[test]
fn what_is_known_about_modules_can_be_kept() {
    let asked = Asked::new("main.slang", &[SLAG_SPIRV]);
    let run = |given: &[u8]| {
        let session = Session::new();
        session.provide("main.slang", SHADER);
        session.provide("scale.slang", SCALE);
        let status = session.provide_checks(given);
        let result = session.compile(&asked.request());
        assert_eq!(result.status(), SLAG_OK);
        (status, result.code(0, 0).to_vec(), session.checks())
    };
    let (status, code, checks) = run(b"nothing yet");
    assert_eq!(status, SLAG_FAILED);
    assert_eq!(run(&checks), (SLAG_OK, code, checks));

    let nobody = null_mut();
    assert!(unsafe { slag_session_checks(nobody) }.data.is_null());
    let status = unsafe { slag_provide_checks(nobody, bytes(b"")) };
    assert_eq!(status, SLAG_INVALID_ARGUMENT);
}

#[test]
fn the_reflection_tells_where_parameters_are() {
    let asked = Asked::new("main.slang", &[SLAG_SPIRV]);
    let session = Session::new();
    session.provide("main.slang", SHADER);
    session.provide("scale.slang", SCALE);
    let result = session.compile(&asked.request());
    let r = unsafe { &*slag_result_reflection(result.0, 0) };
    let params = list(r.scope.parameters, r.scope.parameter_count);
    let params: Vec<_> = params.iter().map(|&p| unsafe { &*p }).collect();
    let names: Vec<_> = params.iter().map(|p| read(p.name)).collect();
    assert_eq!(names, ["material", "smooth", "output"]);

    let block = unsafe { &*params[0].r#type };
    assert_eq!(block.kind, SLAG_TYPE_PARAMETER_BLOCK);
    let material = unsafe { &*block.element };
    assert_eq!(read(material.name), "Material");
    let fields = list(material.fields, material.field_count);
    let map = unsafe { &*fields[1] };
    assert_eq!(read(map.name), "map");
    let texture = unsafe { &*map.r#type };
    assert_eq!(
        (texture.kind, texture.shape),
        (SLAG_TYPE_TEXTURE, SLAG_SHAPE_2D)
    );
    assert_eq!((texture.scalar, texture.columns), (SLAG_FLOAT32, 4));
    let offsets = list(map.offsets, map.offset_count);
    // The buffer with the color has the first binding of the set.
    let at = offsets.iter().find(|o| o.space == SLAG_SPACE_DESCRIPTOR);
    assert_eq!(at.map(|o| o.index), Some(1));

    let output = unsafe { &*params[2].r#type };
    assert_eq!(output.kind, SLAG_TYPE_STRUCTURED_BUFFER);
    assert_eq!((output.stride, output.access), (4, SLAG_ACCESS_READ_WRITE));

    let entries = list(r.entries, r.entry_count);
    let main = unsafe { &*entries[0] };
    assert_eq!((read(main.name), main.stage), ("main", SLAG_STAGE_COMPUTE));
    assert_eq!(main.threads, [4, 1, 1]);
    let used = list(main.used, main.used_count);
    assert_eq!(used.len(), 4);

    let json = read(unsafe { slag_result_json(result.0, 0) });
    assert!(json.contains("\"name\": \"material\""), "{json}");
    assert_eq!(
        unsafe { slag_result_json(result.0, 0) }.data,
        json.as_ptr().cast()
    );
}

#[test]
fn a_program_runs_on_the_cpu() {
    let asked = Asked::new("main.slang", &[SLAG_INTERPRETER]);
    let session = Session::new();
    session.provide("main.slang", SHADER);
    session.provide("scale.slang", SCALE);
    let program = session.compile(&asked.request());
    assert_eq!(program.status(), SLAG_OK, "{}", program.first_text());

    let color = [1f32, 2.0, 3.0, 4.0];
    let texel = [255u8, 0, 0, 255];
    let mut output = [0f32; 4];
    let linear = slag_sampler_desc {
        min: SLAG_FILTER_LINEAR,
        mag: SLAG_FILTER_LINEAR,
        ..new()
    };
    let inputs = [
        slag_input {
            path: text("material.color"),
            data: bytes(&color),
            ..new()
        },
        slag_input {
            kind: SLAG_INPUT_TEXTURE,
            path: text("material.map"),
            data: bytes(&texel),
            format: text("rgba8"),
            shape: SLAG_SHAPE_2D,
            ..new()
        },
        slag_input {
            kind: SLAG_INPUT_SAMPLER,
            path: text("smooth"),
            sampler: &linear,
            ..new()
        },
        slag_input {
            kind: SLAG_INPUT_BUFFER,
            path: text("output"),
            data: bytes(&output.clone()),
            output: output.as_mut_ptr().cast::<c_void>(),
            output_size: size_of_val(&output),
            ..new()
        },
    ];
    let mut desc = slag_run_desc {
        inputs: inputs.as_ptr(),
        input_count: inputs.len(),
        ..new()
    };
    let run = |desc: &slag_run_desc| {
        let mut out = null_mut();
        unsafe { slag_run(program.0, desc, &mut out) };
        Result(out)
    };
    let ran = run(&desc);
    assert_eq!(ran.status(), SLAG_OK, "{}", ran.first_text());
    assert_eq!(output, [3.0, 5.0, 7.0, 9.0]);
    assert_eq!(read(unsafe { slag_result_text(ran.0) }), "4 threads\n");
    assert!(unsafe { slag_result_event(ran.0, 0) }.is_null());

    // The buffer is too small for two groups, which a shader should not do.
    desc.groups = [2, 1, 1];
    let ran = run(&desc);
    let event = unsafe { &*slag_result_event(ran.0, 0) };
    assert_eq!((event.kind, event.count), (SLAG_EVENT_READ_OUTSIDE, 4));
    assert_eq!(
        (read(event.place.path), event.place.line),
        ("main.slang", 14)
    );

    desc.max_work = 10;
    assert_eq!(run(&desc).status(), SLAG_LIMIT);
    desc.input_count = 3;
    desc.max_work = 0;
    let ran = run(&desc);
    assert_eq!(ran.status(), SLAG_FAILED);
    assert_eq!(read(ran.messages()[0].code), "E52013");
}

/// The threads take numbers, which tell in which order they have run.
const TURNS: &str = r#"
RWStructuredBuffer<uint> next;
RWStructuredBuffer<uint2> turns;

[shader("compute")]
[numthreads(1, 1, 1)]
void idle()
{
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint2 taken;
    InterlockedAdd(next[0], 1, taken.x);
    InterlockedAdd(next[0], 1, taken.y);
    turns[id.x] = taken;
    printf("%d of %d; ", id.x, WaveGetLaneCount());
}
"#;

#[test]
fn a_host_chooses_how_a_program_runs() {
    let session = Session::new();
    session.provide("main.slang", TURNS);
    let asked = Asked::new("main.slang", &[SLAG_CHECK_ONLY, SLAG_INTERPRETER]);
    let program = session.compile(&asked.request());
    assert_eq!(program.status(), SLAG_OK, "{}", program.first_text());
    let run = |set: fn(&mut slag_run_desc)| {
        let next = [0_u32];
        let mut turns = [[0_u32; 2]; 4];
        let buffer = |path| slag_input {
            path: text(path),
            kind: SLAG_INPUT_BUFFER,
            ..new()
        };
        let inputs = [
            slag_input {
                data: bytes(&next),
                ..buffer("next")
            },
            slag_input {
                data: bytes(&turns),
                output: turns.as_mut_ptr().cast(),
                output_size: size_of_val(&turns),
                ..buffer("turns")
            },
        ];
        let mut desc = slag_run_desc {
            target: 1,
            entry: 1,
            inputs: inputs.as_ptr(),
            input_count: inputs.len(),
            ..new()
        };
        set(&mut desc);
        let mut out = null_mut();
        let status = unsafe { slag_run(program.0, &desc, &mut out) };
        let ran = Result(out);
        let said = match status {
            SLAG_OK => read(unsafe { slag_result_text(ran.0) }),
            _ => ran.first_text(),
        };
        (status, turns, said.to_string())
    };
    let (status, turns, printed) = run(|_| {});
    assert_eq!(status, SLAG_OK);
    assert_eq!(turns, [[0, 4], [1, 5], [2, 6], [3, 7]]);
    assert_eq!(printed, "0 of 32; 1 of 32; 2 of 32; 3 of 32; ");
    let turns = |set| run(set).1;
    assert_eq!(
        turns(|d| d.is_reversed = SLAG_TRUE),
        [[3, 7], [2, 6], [1, 5], [0, 4]]
    );
    let by_wave = |d: &mut slag_run_desc| (d.is_by_wave, d.wave_size) = (SLAG_TRUE, 2);
    assert_eq!(turns(by_wave), [[0, 2], [1, 3], [4, 6], [5, 7]]);
    assert_eq!(
        run(|d| d.wave_size = 8).2,
        "0 of 8; 1 of 8; 2 of 8; 3 of 8; "
    );

    let ended = |set| {
        let (status, _, said) = run(set);
        (status, said)
    };
    let (status, said) = ended(|d| d.max_text = 20);
    assert!(status == SLAG_FAILED && said.contains("text"), "{said}");
    let (status, said) = ended(|d| d.max_memory = 20);
    assert!(status == SLAG_FAILED && said.contains("memory"), "{said}");
    assert_eq!(ended(|d| d.max_work = 20).0, SLAG_LIMIT);
    assert_eq!(ended(|d| d.entry = 0), (SLAG_OK, String::new()));
    let (status, said) = ended(|d| d.target = 0);
    assert!(
        status == SLAG_INVALID_ARGUMENT && said.contains("desc->target"),
        "{said}"
    );
}

/// Hosts often compile on one thread and create what they need from the code on another.
#[test]
fn a_result_can_be_used_on_other_threads_when_its_session_is_gone() {
    struct Shared(*const slag_result);
    unsafe impl Sync for Shared {}
    impl Shared {
        fn seen(&self) -> (Vec<u8>, String, String) {
            let code = unsafe { slag_result_code(self.0, 0, 0) };
            let json = unsafe { slag_result_json(self.0, 0) };
            let r = unsafe { &*slag_result_reflection(self.0, 0) };
            let entry = unsafe { &**r.entries };
            (
                list(code.data.cast(), code.size).to_vec(),
                read(json).to_string(),
                read(entry.name).to_string(),
            )
        }
    }
    let asked = Asked::new("main.slang", &[SLAG_SPIRV]);
    let session = Session::new();
    session.provide("main.slang", SHADER);
    session.provide("scale.slang", SCALE);
    let result = session.compile(&asked.request());
    assert_eq!(result.status(), SLAG_OK, "{}", result.first_text());
    drop(session);
    let shared = Shared(result.0);
    let all = std::thread::scope(|s| {
        let threads = [0; 4].map(|_| s.spawn(|| shared.seen()));
        threads.map(|t| t.join().unwrap())
    });
    assert!(!all[0].0.is_empty() && all[0].1.contains("\"material\"") && all[0].2 == "main");
    assert!(all.iter().all(|one| *one == all[0]));
}

const SHAPES: &str = r#"
interface IShape { float area(); }
struct Disc : IShape { float r; float area() { return 3 * r * r; } };
namespace flat { struct Box : IShape { float2 s; float area() { return s.x * s.y; } }; }
ConstantBuffer<IShape> shape;
RWStructuredBuffer<float> output;
[shader("compute")]
[numthreads(1, 1, 1)]
void main() { output[0] = shape.area(); }
"#;

/// The program never makes a value of the interface, so only the request says which types there are.
#[test]
fn a_host_puts_values_into_interfaces() {
    let asked = Asked::new("shapes.slang", &[SLAG_INTERPRETER]);
    let session = Session::new();
    session.provide("shapes.slang", SHAPES);
    let conformance = |name, number| slag_conformance_desc {
        r#type: text(name),
        interface_name: text("IShape"),
        has_number: SLAG_TRUE,
        number,
        ..new()
    };
    let conformances = [conformance("Disc", 7), conformance("flat::Box", 4)];
    let request = slag_request {
        conformances: conformances.as_ptr(),
        conformance_count: conformances.len(),
        reports_choices: SLAG_TRUE,
        ..asked.request()
    };
    let program = session.compile(&request);
    assert_eq!(program.status(), SLAG_OK, "{}", program.first_text());
    let codes: Vec<_> = program.messages().iter().map(|m| read(m.code)).collect();
    assert_eq!(codes, ["E50102"]);

    let r = unsafe { &*slag_result_reflection(program.0, 0) };
    let shape = unsafe { &**r.scope.parameters };
    let value = unsafe { &*(*shape.r#type).element };
    assert_eq!(
        (value.kind, read(value.name)),
        (SLAG_TYPE_INTERFACE, "IShape")
    );
    let choices = list(value.choices, value.choice_count);
    let mut known: Vec<_> = choices.iter().map(|c| (c.number, read(c.name))).collect();
    known.sort();
    assert_eq!(known, [(4, "flat::Box"), (7, "Disc")]);
    let flat = choices.iter().find(|c| c.number == 4).unwrap();
    let flat = unsafe { &*flat.r#type };
    assert_eq!((flat.kind, flat.field_count), (SLAG_TYPE_STRUCT, 1));

    let mut output = [0f32];
    let side = [2f32, 5.0];
    let mut inputs = [
        slag_input {
            kind: SLAG_INPUT_TYPE,
            path: text("shape"),
            type_name: text("flat::Box"),
            ..new()
        },
        slag_input {
            path: text("shape.s"),
            data: bytes(&side),
            ..new()
        },
        slag_input {
            kind: SLAG_INPUT_BUFFER,
            path: text("output"),
            data: bytes(&[0f32]),
            output: output.as_mut_ptr().cast::<c_void>(),
            output_size: size_of_val(&output),
            ..new()
        },
    ];
    let run = |inputs: &[slag_input]| {
        let desc = slag_run_desc {
            inputs: inputs.as_ptr(),
            input_count: inputs.len(),
            ..new()
        };
        let mut out = null_mut();
        unsafe { slag_run(program.0, &desc, &mut out) };
        Result(out)
    };
    let ran = run(&inputs);
    assert_eq!(ran.status(), SLAG_OK, "{}", ran.first_text());
    assert_eq!(output, [10.0]);
    inputs[0].type_name = text("Cube");
    assert_eq!(run(&inputs).status(), SLAG_INVALID_ARGUMENT);
}

const RAYS: &str = r#"
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float4> output;

[shader("compute")]
[numthreads(2, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    RayQuery<> q;
    q.TraceRayInline(scene, 0, 1, { float3(id.x * 4 + 0.25, 0.25, 0), 0, float3(0, 0, 1), 100 });
    while (q.Proceed())
        if (q.CandidateType() == CANDIDATE_PROCEDURAL_PRIMITIVE)
            q.CommitProceduralPrimitiveHit(5);
    output[id.x] = float4(q.CommittedStatus(), q.CommittedRayT(), q.CommittedInstanceID(), q.CommittedInstanceIndex());
}
"#;

#[test]
fn a_host_gives_what_rays_can_hit() {
    let asked = Asked::new("rays.slang", &[SLAG_INTERPRETER]);
    let session = Session::new();
    session.provide("rays.slang", RAYS);
    let program = session.compile(&asked.request());
    assert_eq!(program.status(), SLAG_OK, "{}", program.first_text());

    let triangle = [[0f32, 0.0, 3.0], [0.0, 1.0, 3.0], [1.0, 0.0, 3.0]];
    let hidden = [[0f32, 0.0, 1.0], [1.0, 1.0, 2.0]];
    let geometries = [
        slag_geometry_desc {
            corners: bytes(&triangle),
            is_opaque: SLAG_TRUE,
            ..new()
        },
        slag_geometry_desc {
            kind: SLAG_GEOMETRY_BOXES,
            corners: bytes(&hidden),
            ..new()
        },
    ];
    let models = [0, 1].map(|k| slag_model_desc {
        geometries: &geometries[k],
        geometry_count: 1,
        ..new()
    });
    let mut instances = [
        // Nothing says where it is and which rays see it, so it is where its model is, and all of them do.
        slag_instance_desc { id: 7, ..new() },
        slag_instance_desc {
            model: 1,
            id: 8,
            mask: 2,
            ..new()
        },
        slag_instance_desc {
            model: 1,
            id: 9,
            mask: 3,
            transform: [1.0, 0.0, 0.0, 4.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 2.0],
            ..new()
        },
    ];
    let mut output = [[0f32; 4]; 2];
    let mut run = |instances: &[slag_instance_desc]| {
        let scene = slag_scene_desc {
            models: models.as_ptr(),
            model_count: models.len(),
            instances: instances.as_ptr(),
            instance_count: instances.len(),
            ..new()
        };
        let inputs = [
            slag_input {
                kind: SLAG_INPUT_SCENE,
                path: text("scene"),
                scene: &scene,
                ..new()
            },
            slag_input {
                kind: SLAG_INPUT_BUFFER,
                path: text("output"),
                data: bytes(&output.clone()),
                output: output.as_mut_ptr().cast::<c_void>(),
                output_size: size_of_val(&output),
                ..new()
            },
        ];
        let desc = slag_run_desc {
            inputs: inputs.as_ptr(),
            input_count: inputs.len(),
            ..new()
        };
        let mut out = null_mut();
        unsafe { slag_run(program.0, &desc, &mut out) };
        Result(out)
    };
    let ran = run(&instances);
    assert_eq!(ran.status(), SLAG_OK, "{}", ran.first_text());
    assert!(unsafe { slag_result_event(ran.0, 0) }.is_null());

    let told = |r: Result| {
        assert_eq!(r.status(), SLAG_INVALID_ARGUMENT);
        r.first_text().to_string()
    };
    instances[2].model = 2;
    assert_eq!(
        told(run(&instances)),
        "desc->inputs[0]: instance 2 of 'scene' shows model 2, but the scene has 2 models"
    );
    instances[2].mask = 256;
    assert_eq!(
        told(run(&instances)),
        "desc->inputs[0].scene->instances[2].mask is 256, but it has only 8 bits"
    );
    assert_eq!(output, [[1.0, 3.0, 7.0, 0.0], [2.0, 5.0, 9.0, 2.0]]);
}

#[test]
fn a_message_has_places_and_ways_to_fix_it() {
    let asked = Asked::new("main.slang", &[]);
    let session = Session::new();
    session.provide("main.slang", "float3 f(float4 v)\n{\n    return v;\n}\n");
    let result = session.compile(&asked.request());
    assert_eq!(result.status(), SLAG_FAILED);
    let all = result.messages();
    let m = &all[0];
    assert_eq!((m.severity, read(m.code)), (SLAG_ERROR, "E30019"));
    let at = &m.place;
    assert_eq!((read(at.path), at.line, at.column), ("main.slang", 3, 12));
    assert_eq!((at.end_line, at.end_column), (3, 13));
    let help = list(m.help, m.help_count);
    assert_eq!(read(help[0]), "'.xyz' takes the first 3 components");
    let fix = &list(m.fixes, m.fix_count)[0];
    assert_eq!((fix.place.line, fix.place.column), (3, 13));
    assert_eq!(read(fix.replacement), ".xyz");
    assert!(read(m.page).contains("return v;"));
    assert!(read(m.rows).starts_with("E30019\terror\tmain.slang\t3\t12\t3\t13\t"));
}

#[test]
fn work_can_be_done_in_small_steps() {
    let asked = Asked::new("main.slang", &[SLAG_SPIRV, SLAG_HLSL]);
    let session = Session::new();
    session.provide("main.slang", SHADER);
    session.provide("scale.slang", SCALE);
    let at_once = session.compile(&asked.request());

    let session = Session::new();
    session.provide("main.slang", SHADER);
    session.provide("scale.slang", SCALE);
    let request = slag_request {
        work_per_call: 1,
        ..asked.request()
    };
    let mut calls = 0;
    let in_steps = loop {
        let r = session.compile(&request);
        calls += 1;
        if r.status() != SLAG_PAUSED {
            break r;
        }
    };
    assert!(calls > 10, "{calls}");
    for target in [0, 1] {
        assert_eq!(at_once.code(target, 0), in_steps.code(target, 0));
    }
    let request = slag_request {
        work_per_request: 100,
        ..asked.request()
    };
    assert_eq!(Session::new().compile(&request).status(), SLAG_NEED_SOURCE);
    let session = Session::new();
    session.provide("main.slang", SHADER);
    session.provide("scale.slang", SCALE);
    assert_eq!(session.compile(&request).status(), SLAG_LIMIT);
    let limited = |bytes_per_session| {
        session.compile(&slag_request {
            bytes_per_session,
            ..asked.request()
        })
    };
    assert_eq!(limited(100_000).status(), SLAG_LIMIT);
    assert!(session.bytes() < 100_000);
    assert_eq!(limited(100_000_000).status(), SLAG_OK);
    assert!(session.bytes() > 100_000);
    assert_eq!(limited(0).status(), SLAG_OK);
}

/// The version and the capabilities of a target say what a program may use there.
#[test]
fn a_target_has_what_the_host_says() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "RWStructuredBuffer<float> b;
        [shader(\"compute\")] [numthreads(4, 1, 1)]
        void main(uint3 id : SV_DispatchThreadID) { b[id.x] = WaveActiveSum(b[id.x]); }",
    );
    let mut asked = Asked::new("main.slang", &[SLAG_SPIRV, SLAG_HLSL]);
    let codes = |r: &Result| {
        let all = r.messages();
        let all = all.iter().map(|m| {
            assert_eq!(m.target_count, 1);
            (read(m.code).to_string(), unsafe { *m.targets })
        });
        all.collect::<Vec<_>>()
    };
    // Without a version the code asks for what it needs.
    assert_eq!(session.compile(&asked.request()).status(), SLAG_OK);
    for t in &mut asked.targets {
        (t.version_major, t.version_minor) = (1, 3);
    }
    asked.targets[1].version_major = 6;
    asked.targets[1].version_minor = 0;
    let r = session.compile(&asked.request());
    assert_eq!(codes(&r), [("E41013".to_string(), 0)]);
    let help = list(r.messages()[0].help, r.messages()[0].help_count);
    let name = "spvGroupNonUniformArithmetic";
    assert_eq!(
        read(help[0]),
        format!("compile with the capability '{name}'")
    );
    let has = [text(name)];
    asked.targets[0].capabilities = has.as_ptr();
    asked.targets[0].capability_count = 1;
    asked.targets[1].version_major = 5;
    let r = session.compile(&asked.request());
    assert_eq!(codes(&r), [("E41013".to_string(), 1)]);
    let mut request = asked.request();
    request.ignores_capabilities = SLAG_TRUE;
    assert_eq!(session.compile(&request).status(), SLAG_OK);
}

/// Without this, a program could use everything there, and the host would hear nothing of what its version lacks.
#[test]
fn a_version_that_slag_does_not_know_is_refused() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "[shader(\"compute\")] [numthreads(1, 1, 1)] void run() {}",
    );
    let cases = [
        (
            SLAG_SPIRV,
            (1, 7),
            "slag does not know SPIR-V 1.7",
            "1.0, 1.1, ",
        ),
        (
            SLAG_METAL,
            (2, 2),
            "slag does not know Metal 2.2",
            "2.3, 2.4, ",
        ),
        // Its versions have two digits after the point.
        (
            SLAG_GLSL,
            (4, 5),
            "slag does not know GLSL 4.05",
            "4.50, 4.60",
        ),
        (
            SLAG_HLSL,
            (7, 0),
            "slag does not know shader model 7.0",
            "6.10",
        ),
        (
            SLAG_WGSL,
            (1, 0),
            "slag does not know WGSL 1.0",
            "leave it out",
        ),
    ];
    for (format, version, what, help) in cases {
        let mut asked = Asked::new("main.slang", &[format]);
        let t = &mut asked.targets[0];
        (t.version_major, t.version_minor) = version;
        let r = session.compile(&asked.request());
        assert_eq!(r.status(), SLAG_FAILED);
        let all = r.messages();
        assert_eq!(all.len(), 1);
        let m = &all[0];
        assert_eq!((read(m.code), read(m.text)), ("E00014", what));
        let said = read(list(m.help, m.help_count)[0]);
        assert!(said.contains(help), "{said}");
    }
}

/// A container of DXIL names a shader model, and without a wish of the host it is the oldest one that is enough.
#[test]
fn a_container_for_direct3d_has_the_oldest_shader_model_that_is_enough() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "RWStructuredBuffer<uint> b;
        [shader(\"compute\")] [WaveSize(4)] [numthreads(4, 1, 1)]
        void main(uint3 id : SV_DispatchThreadID) { b[id.x] = WaveReadLaneFirst(id.x); }",
    );
    let mut asked = Asked::new("main.slang", &[SLAG_DXIL]);
    // The part with the bitcode begins with the kind of the shader and its model.
    let model = |r: &Result| {
        let code = r.code(0, 0);
        assert_eq!(&code[..4], b"DXBC");
        let at = code.windows(4).rposition(|w| w == b"DXIL").unwrap();
        (code[at - 8] >> 4, code[at - 8] & 15)
    };
    let r = session.compile(&asked.request());
    assert_eq!(r.status(), SLAG_OK, "{}", r.first_text());
    assert_eq!(model(&r), (6, 6));
    (
        asked.targets[0].version_major,
        asked.targets[0].version_minor,
    ) = (6, 8);
    assert_eq!(model(&session.compile(&asked.request())), (6, 8));
    // A library has the digest and the runtime data, but no signature of an input.
    let holds = |r: &Result, part: &[u8; 4]| r.code(0, 0).windows(4).any(|w| w == part);
    assert!(!holds(&session.compile(&asked.request()), b"RDAT"));
    asked.targets[0].library = SLAG_TRUE;
    let library = session.compile(&asked.request());
    assert!(holds(&library, b"RDAT") && !holds(&library, b"ISG1"));
    asked.targets[0].library = SLAG_FALSE;
    (
        asked.targets[0].version_major,
        asked.targets[0].version_minor,
    ) = (6, 5);
    assert_eq!(session.compile(&asked.request()).status(), SLAG_FAILED);
}

/// Fields of some bits lie in memory as the program that fills the buffer has them.
#[test]
fn a_host_says_how_bits_are_packed() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "struct S { uint8_t a : 3; uint b : 5; };
        RWStructuredBuffer<S> s;
        [shader(\"compute\")] [numthreads(1, 1, 1)]
        void main() { s[0].b = 1; }",
    );
    let asked = Asked::new("main.slang", &[SLAG_SPIRV]);
    let mut request = asked.request();
    let mut strides = Vec::new();
    for packing in [SLAG_PACKING_DENSE, SLAG_PACKING_MSVC] {
        request.bit_packing = packing;
        let result = session.compile(&request);
        assert_eq!(result.status(), SLAG_OK, "{}", result.first_text());
        let r = unsafe { &*slag_result_reflection(result.0, 0) };
        let params = list(r.scope.parameters, r.scope.parameter_count);
        strides.push(unsafe { (*(*params[0]).r#type).stride });
    }
    assert_eq!(strides, [4, 8]);
}

/// Modules of the library that may still change need the consent of the host.
#[test]
fn a_host_allows_experimental_modules() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "import slang.functional;
        RWStructuredBuffer<int> b;
        [shader(\"compute\")] [numthreads(1, 1, 1)]
        void main() { int a[2] = { 1, 2 }; b[0] = a.map((int x) => x + b[1])[1]; }",
    );
    let asked = Asked::new("main.slang", &[SLAG_SPIRV]);
    let mut request = asked.request();
    request.is_complete = SLAG_TRUE;
    let refused = session.compile(&request);
    assert_eq!(read(refused.messages()[0].code), "E00104");
    request.allows_experimental_modules = SLAG_TRUE;
    let allowed = session.compile(&request);
    assert_eq!(allowed.status(), SLAG_OK, "{}", allowed.first_text());
}

/// Without a format in the code, the host may bind an image of any format that has integers.
#[test]
fn a_host_can_leave_the_formats_of_images_open() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "RWTexture2D<uint> image;
        [shader(\"compute\")] [numthreads(1, 1, 1)] void main() { image[uint2(0)] = 1; }",
    );
    let asked = Asked::new("main.slang", &[SLAG_GLSL]);
    let mut request = asked.request();
    for (is_open, layout, format) in [
        (SLAG_FALSE, "layout(r32ui)\n", "r32ui"),
        (SLAG_TRUE, "GL_EXT_shader_image_load_formatted", ""),
    ] {
        request.leaves_formats_open = is_open;
        let result = session.compile(&request);
        assert_eq!(result.status(), SLAG_OK, "{}", result.first_text());
        let code = String::from_utf8_lossy(result.code(0, 0)).into_owned();
        assert!(code.contains(layout), "{code}");
        let r = unsafe { &*slag_result_reflection(result.0, 0) };
        let params = list(r.scope.parameters, r.scope.parameter_count);
        assert_eq!(read(unsafe { (*params[0]).format }), format);
    }
}

/// Changes one field of a target.
type Choice = fn(&mut slag_target_desc);

#[test]
fn a_host_chooses_what_the_code_is_like() {
    let source = "RWTexture2D<float> image; Texture2D nobody; cbuffer Data { float shade; };
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { image[uint2(0)] = shade * 2 + 1; }
";
    let session = Session::new();
    session.provide("main.slang", source);
    let code = |format, choose: Choice| {
        let mut asked = Asked::new("main.slang", &[format]);
        choose(&mut asked.targets[0]);
        let r = session.compile(&asked.request());
        assert_eq!(r.status(), SLAG_OK, "{}", r.first_text());
        String::from_utf8_lossy(r.code(0, 0)).into_owned()
    };
    let changes: [(slag_format, Choice, &str); 7] = [
        (SLAG_HLSL, |t| t.keeps_names = SLAG_TRUE, "cbuffer Data "),
        (
            SLAG_HLSL,
            |t| t.spreads_buffers = SLAG_TRUE,
            "register(b0)\n{\n    float shade_0;\n}",
        ),
        (SLAG_HLSL, |t| t.keeps_parameters = SLAG_TRUE, "nobody_0"),
        (SLAG_HLSL, |t| t.exact_arithmetic = SLAG_TRUE, "precise "),
        (
            SLAG_GLSL,
            |t| {
                t.lines = SLAG_LINES_FILES_AND_LINES;
                t.line_files = SLAG_LINE_FILES_NAMES;
            },
            "#line 2 \"main.slang\"",
        ),
        (
            SLAG_SPIRV,
            |t| {
                t.lines = SLAG_LINES_FILES_AND_LINES;
                t.has_sources = SLAG_TRUE;
            },
            "Texture2D nobody;",
        ),
        (SLAG_SPIRV, |t| t.tells_types = SLAG_TRUE, "texture2d"),
    ];
    for (i, (format, choose, part)) in changes.into_iter().enumerate() {
        let (before, after) = (code(format, |_| {}), code(format, choose));
        assert!(!before.contains(part), "{i}: {before}");
        assert!(after.contains(part), "{i}: {after}");
    }
    let registers = |choose| code(SLAG_HLSL, choose).matches("register(").count();
    assert_eq!(registers(|_| {}), 2);
    assert_eq!(registers(|t| t.only_named_registers = SLAG_TRUE), 0);
    let hidden = code(SLAG_HLSL, |t| t.hides_names = SLAG_TRUE);
    assert!(
        !hidden.contains(" shade") && !hidden.contains("image"),
        "{hidden}"
    );
}

#[test]
fn a_host_gets_the_debug_information_in_a_second_module() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "[shader(\"compute\")] [numthreads(1,1,1)] void main() {}",
    );
    let mut asked = Asked::new("main.slang", &[SLAG_SPIRV]);
    let described = |r: &Result| unsafe { slag_result_description(r.0, 0, 0) };
    asked.targets[0].lines = SLAG_LINES_FULL;
    let whole = session.compile(&asked.request());
    assert!(described(&whole).data.is_null());
    asked.targets[0].separates_debug = SLAG_TRUE;
    let r = session.compile(&asked.request());
    let more: &[u8] = list(described(&r).data.cast(), described(&r).size);
    let says = |code: &[u8]| code.windows(10).any(|w| w == b"numthreads");
    assert!(says(more) && says(whole.code(0, 0)) && !says(r.code(0, 0)));
}

#[test]
fn a_host_chooses_how_stages_meet_the_rasterizer() {
    let source = "[shader(\"vertex\")] float4 up() : SV_Position { return 1; }
[shader(\"fragment\")] float4 paint(float4 at : SV_Position) : SV_Target { return at.w; }
";
    let session = Session::new();
    session.provide("main.slang", source);
    let mut asked = Asked::new("main.slang", &[SLAG_GLSL]);
    asked.targets[0].separate = SLAG_TRUE;
    let glsl = |asked: &Asked, entry| {
        let r = session.compile(&asked.request());
        String::from_utf8(r.code(0, entry).to_vec()).unwrap()
    };
    assert!(!glsl(&asked, 0).contains("-") && !glsl(&asked, 1).contains("1.0 /"));
    asked.targets[0].turns_y = SLAG_TRUE;
    asked.targets[0].inverts_w = SLAG_TRUE;
    let (up, paint) = (glsl(&asked, 0), glsl(&asked, 1));
    assert!(up.contains("-"), "{up}");
    assert!(paint.contains("1.0 /"), "{paint}");
}

#[test]
fn a_host_chooses_how_descriptor_heaps_are_laid_out() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "[shader(\"compute\")] [numthreads(1,1,1)] void main() {}",
    );
    let mut asked = Asked::new("main.slang", &[SLAG_SPIRV]);
    asked.targets[0].resource_heap_stride = 64;
    asked.targets[0].sampler_heap_stride = 32;
    assert_eq!(session.compile(&asked.request()).status(), SLAG_OK);
    asked.targets[0].has_unified_heap_stride = SLAG_TRUE;
    let r = session.compile(&asked.request());
    assert_eq!(r.status(), SLAG_INVALID_ARGUMENT);
    assert!(r.first_text().contains("resource_heap_stride has to be 0"));
}

#[test]
fn a_host_chooses_the_dialect_and_what_is_checked() {
    let source = "enum Color { Red, Green };
struct V { float4 at; };
uniform int level;
int green() { level = 2; return int(Green); }
[shader(\"vertex\")] V main() { V v; return v; }
";
    let session = Session::new();
    session.provide("main.hlsl", source);
    let asked = Asked::new("main.hlsl", &[SLAG_CHECK_ONLY]);
    let codes = |r: &slag_request| -> Vec<String> {
        let result = session.compile(r);
        let messages = result.messages();
        messages.iter().map(|m| read(m.code).into()).collect()
    };
    let mut r = asked.request();
    assert_eq!(codes(&r), ["E30011", "E30015"]);
    r.allows_assigned_parameters = SLAG_TRUE;
    assert_eq!(codes(&r), ["E30015"]);
    r.has_unscoped_enums = SLAG_TRUE;
    let plain = codes(&r);
    assert!(!plain.contains(&"E30015".into()) && !plain.is_empty());
    r.only_essential_checks = SLAG_TRUE;
    assert_eq!(codes(&r), [""; 0]);
    let position = [38052];
    r.shown = position.as_ptr();
    r.shown_count = 1;
    assert_eq!(codes(&r), ["E38052"]);
    (r.shown_count, r.shows_pedantic_warnings) = (0, SLAG_TRUE);
    assert_eq!(codes(&r), ["E38052"]);
    let source = "cbuffer Data { float4 a; }; float4 f() { return Data.a; }";
    session.provide("data.slang", source);
    let asked = Asked::new("data.slang", &[SLAG_CHECK_ONLY]);
    let mut r = asked.request();
    assert_eq!(codes(&r), ["E30015"]);
    r.has_named_blocks = SLAG_TRUE;
    assert_eq!(codes(&r), [""; 0]);
    session.provide("zero.slang", "int f() { int x; return x; }");
    let asked = Asked::new("zero.slang", &[SLAG_CHECK_ONLY]);
    let mut r = asked.request();
    assert_eq!(codes(&r), ["E41016"]);
    r.zeroes_variables = SLAG_TRUE;
    assert_eq!(codes(&r), [""; 0]);
}

#[test]
fn a_host_chooses_what_happens_to_denormal_numbers() {
    let session = Session::new();
    session.provide(
        "main.slang",
        "[shader(\"compute\")] [numthreads(1,1,1)] void main() {}",
    );
    let asked = Asked::new("main.slang", &[SLAG_SPIRV]);
    let mut r = asked.request();
    let before = session.compile(&r).code(0, 0).len();
    r.denormals_32 = SLAG_DENORMALS_FLUSH;
    assert!(session.compile(&r).code(0, 0).len() > before);
    r.denormals_32 = slag_denormals(9);
    let wrong = session.compile(&r);
    assert_eq!(
        wrong.first_text(),
        "request->denormals_32 is 9, which has no meaning"
    );
}

#[test]
fn a_host_can_ask_for_the_preprocessed_files() {
    let session = Session::new();
    session.provide("main.slang", "#define N 3\nint a = N; // three\n");
    session.provide("more.slang", "#ifdef N\nint b;\n#endif\nint c;\n");
    let files = [text("main.slang"), text("more.slang")];
    let module = slag_module_desc {
        files: files.as_ptr(),
        file_count: 2,
        ..new()
    };
    let target = slag_target_desc {
        format: SLAG_PREPROCESSED,
        ..new()
    };
    let r = session.compile(&slag_request {
        modules: &module,
        module_count: 1,
        targets: &target,
        target_count: 1,
        ..new()
    });
    assert_eq!(r.code(0, 0), b"int a = 3 ; \n");
    assert_eq!(r.code(0, 1), b"int c ; \n");
    let none = unsafe { slag_result_code(r.0, 0, 2) };
    assert!(none.data.is_null());
}

/// Every wrong value is reported by the name that it has in the header.
#[test]
fn mistakes_of_the_host_are_named() {
    let session = Session::new();
    let told = |request: &slag_request| {
        let r = session.compile(request);
        assert_eq!(r.status(), SLAG_INVALID_ARGUMENT);
        r.first_text().to_string()
    };
    let mut asked = Asked::new("main.slang", &[SLAG_SPIRV, SLAG_METAL]);
    let mut request = asked.request();
    request.size = 0;
    let no_size = "request.size is not set to the size of the struct";
    assert_eq!(told(&request), no_size);
    request = asked.request();
    request.targets = null();
    let no_targets = "request->targets is NULL, but there should be 2";
    assert_eq!(told(&request), no_targets);
    asked.targets[1].format = slag_format(99);
    let no_format = "request->targets[1].format is 99, which has no meaning";
    assert_eq!(told(&asked.request()), no_format);
    asked.targets[1].format = SLAG_METAL;
    asked.targets[0].separate = slag_bool(2);
    let no_flag = "request->targets[0].separate is 2, but it has to be 0 or 1";
    assert_eq!(told(&asked.request()), no_flag);
    asked.targets[0].separate = SLAG_FALSE;
    let has = [text("SPV_KHR_ray_query"), text("fast")];
    asked.targets[1].capabilities = has.as_ptr();
    asked.targets[1].capability_count = 2;
    let no_capability = "request->targets[1].capabilities[1] is 'fast', which slag does not know";
    assert_eq!(told(&asked.request()), no_capability);
    asked.targets[1].capability_count = 0;
    let entries = [slag_entry_desc {
        module: 1,
        name: text("main"),
        ..new()
    }];
    request = asked.request();
    (request.entries, request.entry_count) = (entries.as_ptr(), 1);
    let no_module = "request->entries[0].module is 1, but the request has 1 modules";
    assert_eq!(told(&request), no_module);
    let latin = [0xe9u8];
    let search = [slag_str {
        data: latin.as_ptr().cast(),
        size: 1,
    }];
    request = asked.request();
    (request.search_paths, request.search_path_count) = (search.as_ptr(), 1);
    assert_eq!(told(&request), "request->search_paths[0] is not UTF-8");
    assert_eq!(told(&unsafe { std::mem::zeroed() }), no_size);

    let mut out = null_mut();
    unsafe {
        assert_eq!(
            slag_compile(null_mut(), &request, &mut out),
            SLAG_INVALID_ARGUMENT
        );
        assert_eq!(Result(out).first_text(), "session is NULL");
        assert_eq!(
            slag_compile(session.0, null(), &mut out),
            SLAG_INVALID_ARGUMENT
        );
        assert_eq!(Result(out).first_text(), "request is NULL");
        assert_eq!(
            slag_compile(session.0, &request, null_mut()),
            SLAG_INVALID_ARGUMENT
        );
        assert_eq!(
            slag_session_create(null(), null_mut()),
            SLAG_INVALID_ARGUMENT
        );
        assert_eq!(
            slag_provide_absent(null_mut(), text("a")),
            SLAG_INVALID_ARGUMENT
        );
        assert_eq!(
            slag_provide_absent(session.0, search[0]),
            SLAG_INVALID_ARGUMENT
        );
        assert_eq!(slag_result_status(null()), SLAG_INVALID_ARGUMENT);
        assert!(slag_result_message(null(), 0).is_null());
        assert_eq!(slag_run(null(), null(), &mut out), SLAG_INVALID_ARGUMENT);
        assert_eq!(Result(out).first_text(), "program is NULL");
        slag_session_destroy(null_mut());
        slag_result_destroy(null_mut());
    }
}

/// A host that was built with an older or newer header works, as long as it asks for nothing that slag does not know.
#[test]
fn structs_can_have_the_size_of_another_version() {
    #[repr(C)]
    struct Newer {
        known: slag_target_desc,
        more: [u64; 2],
    }
    let session = Session::new();
    session.provide(
        "main.slang",
        "[shader(\"compute\")] [numthreads(1,1,1)] void main() {}",
    );
    let asked = Asked::new("main.slang", &[]);
    let compile = |targets: *const slag_target_desc, count| {
        session.compile(&slag_request {
            targets,
            target_count: count,
            ..asked.request()
        })
    };
    let newer = |format, more| Newer {
        known: slag_target_desc {
            size: size_of::<Newer>(),
            format,
            ..new()
        },
        more,
    };
    let two = [newer(SLAG_SPIRV, [0, 0]), newer(SLAG_METAL, [0, 0])];
    let r = compile(two.as_ptr().cast(), 2);
    assert_eq!(r.status(), SLAG_OK, "{}", r.first_text());
    assert!(
        std::str::from_utf8(r.code(1, 0))
            .unwrap()
            .contains("kernel")
    );
    let r = compile([newer(SLAG_SPIRV, [0, 1])].as_ptr().cast(), 1);
    assert_eq!(r.status(), SLAG_INVALID_ARGUMENT);
    assert!(
        r.first_text().contains("does not know"),
        "{}",
        r.first_text()
    );

    // An old header with nothing after the format, and with other data behind the struct.
    let old = [size_of::<usize>() + 8, SLAG_WGSL.0 as usize, 77, 77];
    let r = compile(old.as_ptr().cast(), 1);
    assert_eq!(r.status(), SLAG_OK, "{}", r.first_text());
    assert!(
        std::str::from_utf8(r.code(0, 0))
            .unwrap()
            .contains("@compute")
    );
}

#[test]
fn the_library_says_what_it_can_do() {
    let known = |f| unsafe { slag_has_format(f) } == 1;
    assert!(known(SLAG_SPIRV) && known(SLAG_INTERPRETER) && known(SLAG_DXIL));
    assert!(known(SLAG_PREPROCESSED));
    assert!(!known(slag_format(99)));
    assert_eq!(unsafe { slag_version() }, 1000);
}
