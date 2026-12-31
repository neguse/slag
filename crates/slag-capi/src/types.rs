//! The structs and numbers that cross the border.
//!
//! In structs that the host fills in, zero always means the default, so that a host only writes what it wants to be different.

use crate::decl::{constants, records};
use core::ffi::{c_char, c_void};

constants! {
    /// What became of a call.
    slag_status: i32 {
        SLAG_OK = 0,
        /// The program has mistakes. The messages describe them.
        SLAG_FAILED = 1,
        /// Provide what `slag_result_missing` lists, and call again.
        SLAG_NEED_SOURCE = 2,
        /// The work allowed for one call is done. Call again with the same request to go on.
        SLAG_PAUSED = 3,
        /// The work allowed for the request is done, or the session would hold more bytes than it may.
        SLAG_LIMIT = 4,
        /// The host made a mistake. The message of the result says which one.
        SLAG_INVALID_ARGUMENT = 5,
        /// slag has a defect. The message of the result describes it. The session cannot be used any more.
        SLAG_INTERNAL_ERROR = 6,
    }
    /// What is neither 0 nor 1 is a mistake.
    slag_bool: u32 {
        SLAG_FALSE = 0,
        SLAG_TRUE = 1,
    }
    slag_language: u32 {
        /// The file name decides: `.hlsl`, the names of GLSL, or else Slang.
        SLAG_LANGUAGE_FROM_NAME = 0,
        SLAG_LANGUAGE_SLANG = 1,
        SLAG_LANGUAGE_HLSL = 2,
        SLAG_LANGUAGE_GLSL = 3,
    }
    /// What to make of a program.
    slag_format: u32 {
        /// Only messages.
        SLAG_CHECK_ONLY = 0,
        SLAG_SPIRV = 1,
        SLAG_METAL = 2,
        SLAG_WGSL = 3,
        SLAG_HLSL = 4,
        SLAG_GLSL = 5,
        /// A program for `slag_run`. It has no code.
        SLAG_INTERPRETER = 6,
        /// A container for Direct3D 12, with the digest that it checks.
        /// It has one entry point. Several entry points together make a library.
        SLAG_DXIL = 7,
        /// The tokens of the files after preprocessing, as text. Nothing else is made of the program then.
        /// The code with number 0 is that of the first file, and so on, without regard to entry points.
        SLAG_PREPROCESSED = 8,
    }
    slag_stage: u32 {
        /// The attribute of the function decides.
        SLAG_STAGE_NONE = 0,
        SLAG_STAGE_VERTEX = 1,
        SLAG_STAGE_HULL = 2,
        SLAG_STAGE_DOMAIN = 3,
        SLAG_STAGE_GEOMETRY = 4,
        SLAG_STAGE_FRAGMENT = 5,
        SLAG_STAGE_COMPUTE = 6,
        SLAG_STAGE_RAY_GENERATION = 7,
        SLAG_STAGE_INTERSECTION = 8,
        SLAG_STAGE_ANY_HIT = 9,
        SLAG_STAGE_CLOSEST_HIT = 10,
        SLAG_STAGE_MISS = 11,
        SLAG_STAGE_CALLABLE = 12,
        SLAG_STAGE_MESH = 13,
        SLAG_STAGE_AMPLIFICATION = 14,
        /// A node of a work graph.
        SLAG_STAGE_NODE = 15,
    }
    slag_matrix_order: u32 {
        /// Rows lie one after the other.
        SLAG_ROW_MAJOR = 0,
        SLAG_COLUMN_MAJOR = 1,
    }
    /// How neighbouring fields of some bits, such as `uint a : 3;`, share an integer.
    slag_bit_packing: u32 {
        /// The first field has the lowest bits, and fields with types of different sizes may share.
        SLAG_PACKING_DENSE = 0,
        /// The first field has the lowest bits, and a type of another size starts a new integer.
        SLAG_PACKING_MSVC = 1,
        /// As `SLAG_PACKING_MSVC`, but the first field has the highest bits.
        SLAG_PACKING_MSVC_FROM_TOP = 2,
    }
    /// How data lies in a buffer.
    slag_rules: u32 {
        /// Those that are usual for the target.
        SLAG_RULES_DEFAULT = 0,
        SLAG_RULES_STD140 = 1,
        SLAG_RULES_STD430 = 2,
        /// Every number is aligned to its own size.
        SLAG_RULES_SCALAR = 3,
        SLAG_RULES_D3D_CONSTANT_BUFFER = 4,
        /// As `SLAG_RULES_SCALAR`, but the size of a struct is a multiple of its alignment.
        SLAG_RULES_D3D_STRUCTURED_BUFFER = 5,
        SLAG_RULES_METAL = 6,
        SLAG_RULES_WGSL = 7,
        SLAG_RULES_C = 8,
    }
    /// How much the code tells about its source.
    slag_lines: u32 {
        SLAG_LINES_NONE = 0,
        SLAG_LINES_FILES_AND_LINES = 1,
        /// Also the texts of the files, functions and variables, where the language has a form for them.
        SLAG_LINES_FULL = 2,
    }
    /// How `#line` names a file.
    slag_line_files: u32 {
        /// As every compiler of the language takes it.
        SLAG_LINE_FILES_USUAL = 0,
        /// By its name. A compiler of GLSL needs an extension for that.
        SLAG_LINE_FILES_NAMES = 1,
        /// By a number, as in GLSL. Compilers of the other languages do not take it.
        SLAG_LINE_FILES_NUMBERS = 2,
    }
    /// What happens to numbers closer to zero than the smallest one with all of its digits.
    slag_denormals: u32 {
        /// What the device likes best.
        SLAG_DENORMALS_ANY = 0,
        SLAG_DENORMALS_PRESERVE = 1,
        /// Arithmetic takes them for zero and gives zero in their place.
        SLAG_DENORMALS_FLUSH = 2,
    }
    slag_need: u32 {
        /// The request names the file.
        SLAG_NEED_MAIN = 0,
        SLAG_NEED_INCLUDE = 1,
        SLAG_NEED_IMPORT = 2,
        /// `__include`, a further file of the same module.
        SLAG_NEED_PART = 3,
    }
    slag_severity: u32 {
        SLAG_NOTE = 0,
        SLAG_WARNING = 1,
        SLAG_ERROR = 2,
    }
    /// What bindings and sizes count.
    slag_space: u32 {
        /// Bytes of a buffer.
        SLAG_SPACE_BYTES = 0,
        /// Vulkan and WebGPU: bindings of a descriptor set or bind group.
        SLAG_SPACE_DESCRIPTOR = 1,
        /// Direct3D: registers `b`, `t`, `u` and `s`. The set is the register space.
        /// With `shifts` they also occur on Vulkan and WebGPU, where each one is the descriptor with the same set and number.
        SLAG_SPACE_B_REGISTER = 2,
        SLAG_SPACE_T_REGISTER = 3,
        SLAG_SPACE_U_REGISTER = 4,
        SLAG_SPACE_S_REGISTER = 5,
        SLAG_SPACE_METAL_BUFFER = 6,
        SLAG_SPACE_METAL_TEXTURE = 7,
        SLAG_SPACE_METAL_SAMPLER = 8,
        /// Members of a Metal argument buffer.
        SLAG_SPACE_METAL_ARGUMENT = 9,
        SLAG_SPACE_PUSH_CONSTANT = 10,
        SLAG_SPACE_SHADER_RECORD = 11,
        SLAG_SPACE_INPUT_ATTACHMENT = 12,
        /// Whole descriptor sets, bind groups or register spaces.
        SLAG_SPACE_SET = 13,
        /// How many sets to add to those of everything inside.
        SLAG_SPACE_FIRST_SET = 14,
        /// Locations of what comes from the stage before.
        SLAG_SPACE_INPUT = 15,
        SLAG_SPACE_OUTPUT = 16,
        SLAG_SPACE_SPECIALIZATION_CONSTANT = 17,
        SLAG_SPACE_RAY_PAYLOAD = 18,
        SLAG_SPACE_HIT_ATTRIBUTE = 19,
        SLAG_SPACE_CALLABLE_PAYLOAD = 20,
        /// Values of interfaces whose type a request can fix, in the order of `arguments`.
        SLAG_SPACE_INTERFACE_TYPE = 21,
        SLAG_SPACE_INTERFACE_VALUE = 22,
    }
    slag_type_kind: u32 {
        /// Something that has no layout, such as the result of a function without one.
        SLAG_TYPE_NONE = 0,
        SLAG_TYPE_SCALAR = 1,
        SLAG_TYPE_VECTOR = 2,
        SLAG_TYPE_MATRIX = 3,
        SLAG_TYPE_ARRAY = 4,
        SLAG_TYPE_STRUCT = 5,
        SLAG_TYPE_CONSTANT_BUFFER = 6,
        /// A constant buffer together with the resources of its struct.
        SLAG_TYPE_PARAMETER_BLOCK = 7,
        SLAG_TYPE_STRUCTURED_BUFFER = 8,
        /// `ByteAddressBuffer` and its relatives.
        SLAG_TYPE_RAW_BUFFER = 9,
        /// Also typed buffers, whose shape is `SLAG_SHAPE_BUFFER`.
        SLAG_TYPE_TEXTURE = 10,
        SLAG_TYPE_SAMPLER = 11,
        /// A texture and its sampler in one parameter.
        SLAG_TYPE_TEXTURE_AND_SAMPLER = 12,
        SLAG_TYPE_ACCELERATION_STRUCTURE = 13,
        SLAG_TYPE_POINTER = 14,
        /// The vertices that a geometry shader writes.
        SLAG_TYPE_STREAM = 15,
        /// Something else. `name` says what.
        SLAG_TYPE_OTHER = 16,
        /// A value of an interface. `choices` says which types it can have.
        SLAG_TYPE_INTERFACE = 17,
    }
    slag_scalar: u32 {
        SLAG_SCALAR_NONE = 0,
        SLAG_BOOL = 1,
        SLAG_INT8 = 2,
        SLAG_INT16 = 3,
        SLAG_INT32 = 4,
        SLAG_INT64 = 5,
        SLAG_UINT8 = 6,
        SLAG_UINT16 = 7,
        SLAG_UINT32 = 8,
        SLAG_UINT64 = 9,
        SLAG_FLOAT16 = 10,
        SLAG_FLOAT32 = 11,
        SLAG_FLOAT64 = 12,
    }
    slag_shape: u32 {
        SLAG_SHAPE_NONE = 0,
        SLAG_SHAPE_1D = 1,
        SLAG_SHAPE_2D = 2,
        SLAG_SHAPE_3D = 3,
        SLAG_SHAPE_CUBE = 4,
        /// A row of texels without mip levels.
        SLAG_SHAPE_BUFFER = 5,
        /// What an earlier subpass has written for the pixel.
        SLAG_SHAPE_SUBPASS = 6,
    }
    slag_access: u32 {
        SLAG_ACCESS_READ = 0,
        SLAG_ACCESS_READ_WRITE = 1,
        SLAG_ACCESS_WRITE = 2,
        SLAG_ACCESS_ORDERED = 3,
        SLAG_ACCESS_APPEND = 4,
        SLAG_ACCESS_CONSUME = 5,
        /// A texture that notes the most detailed level that each region of another one needed.
        SLAG_ACCESS_MIN_MIP = 6,
        /// A texture that notes which regions of which levels of another one were used.
        SLAG_ACCESS_MIP_REGION = 7,
    }
    slag_argument_kind: u32 {
        SLAG_ARGUMENT_OTHER = 0,
        SLAG_ARGUMENT_INTEGER = 1,
        SLAG_ARGUMENT_NUMBER = 2,
        SLAG_ARGUMENT_TEXT = 3,
    }
    /// What the host gives to a program that runs in the interpreter.
    slag_input_kind: u32 {
        /// Bytes that go to a place, such as a field of a constant buffer, or the value of a specialization constant.
        SLAG_INPUT_DATA = 0,
        /// A buffer. If the parameter is a pointer, it points to the buffer.
        SLAG_INPUT_BUFFER = 1,
        SLAG_INPUT_TEXTURE = 2,
        SLAG_INPUT_SAMPLER = 3,
        /// The type of a value of an interface. Later paths then lead to what is in a value of that type.
        SLAG_INPUT_TYPE = 4,
        /// What rays can hit, for an acceleration structure.
        SLAG_INPUT_SCENE = 5,
    }
    slag_geometry_kind: u32 {
        /// Three corners for each.
        SLAG_GEOMETRY_TRIANGLES = 0,
        /// The smallest and the largest corner of each. The shader finds out what is inside.
        SLAG_GEOMETRY_BOXES = 1,
    }
    /// What an instance says about hits that count without asking the shader.
    slag_opacity: u32 {
        /// The geometries of the model decide.
        SLAG_OPACITY_OF_MODEL = 0,
        SLAG_OPACITY_OPAQUE = 1,
        SLAG_OPACITY_NOT_OPAQUE = 2,
    }
    slag_filter: u32 {
        SLAG_FILTER_NEAREST = 0,
        SLAG_FILTER_LINEAR = 1,
    }
    /// What a coordinate outside of 0 to 1 means.
    slag_address: u32 {
        SLAG_ADDRESS_WRAP = 0,
        SLAG_ADDRESS_MIRROR = 1,
        SLAG_ADDRESS_CLAMP = 2,
        SLAG_ADDRESS_BORDER = 3,
        SLAG_ADDRESS_MIRROR_ONCE = 4,
    }
    slag_compare: u32 {
        SLAG_COMPARE_NEVER = 0,
        SLAG_COMPARE_LESS = 1,
        SLAG_COMPARE_EQUAL = 2,
        SLAG_COMPARE_LESS_EQUAL = 3,
        SLAG_COMPARE_GREATER = 4,
        SLAG_COMPARE_NOT_EQUAL = 5,
        SLAG_COMPARE_GREATER_EQUAL = 6,
        SLAG_COMPARE_ALWAYS = 7,
    }
    /// Something that a shader should not do. The interpreter goes on with a fixed result, but a GPU may do something else.
    slag_event_kind: u32 {
        SLAG_EVENT_READ_OUTSIDE = 0,
        SLAG_EVENT_WRITE_OUTSIDE = 1,
        /// Nothing is bound to a resource that is used.
        SLAG_EVENT_MISSING_RESOURCE = 2,
        /// The language does not say what happens.
        /// Something was read before it was written, a floating-point number became an integer that cannot hold it, the lower limit of a `clamp` is above the upper one, or a place in a raw buffer is no multiple of the size of what is there.
        SLAG_EVENT_UNDEFINED = 3,
        SLAG_EVENT_DIVISION_BY_ZERO = 4,
        /// Only some threads of a group reached a barrier.
        SLAG_EVENT_SPLIT_BARRIER = 5,
        SLAG_EVENT_UNREACHABLE = 6,
    }
}

records! {
    /// Text in UTF-8. What slag returns also ends with a NUL byte that `size` does not count.
    slag_str {
        data: *const c_char,
        size: usize,
    }
    /// What slag returns also ends with a NUL byte that `size` does not count.
    slag_bytes {
        data: *const c_void,
        size: usize,
    }
    slag_define {
        name: slag_str,
        value: slag_str,
    }
    slag_session_desc {
        size: usize,
    }
    /// One translation unit. Its files make up one module.
    slag_module_desc {
        size: usize,
        /// Empty to use the name that the source gives, or that of the first file.
        name: slag_str,
        files: *const slag_str,
        file_count: usize,
        language: slag_language,
        /// The types of the values of interfaces in the parameters outside of functions, in the order of the source.
        /// `__Dynamic` stands for one that is only known when the program runs. Without any, all are like that.
        arguments: *const slag_str,
        argument_count: usize,
    }
    slag_entry_desc {
        size: usize,
        /// The position of the module in the request.
        module: u32,
        stage: slag_stage,
        /// The name of the function, with its generic arguments if it has any, such as `shade<Metal>`.
        name: slag_str,
        /// The generic arguments if the name has none, then the types of the values of interfaces in the parameters.
        arguments: *const slag_str,
        argument_count: usize,
    }
    /// A type that the host puts into values of an interface. The program may never do that itself, and then it does not know the type.
    slag_conformance_desc {
        size: usize,
        /// The position of the module in the request, from which the names are seen.
        module: u32,
        r#type: slag_str,
        interface_name: slag_str,
        /// To choose what the header of a value has for the type. Otherwise the types of an interface get the numbers from 0 on that are left.
        has_number: slag_bool,
        number: u32,
    }
    /// Adds a number to the bindings that come from one kind of Direct3D register. A negative one makes them smaller.
    /// In Metal, buffers move with `b`, textures with `t` and samplers with `s`.
    slag_shift {
        /// One of the four kinds of registers.
        space: slag_space,
        /// The descriptor set, or `SLAG_ALL_SETS`.
        set: u32,
        by: i32,
    }
    slag_target_desc {
        size: usize,
        format: slag_format,
        /// The newest version that the code may need, such as 1 and 3 for SPIR-V 1.3. For HLSL and DXIL it is the shader model.
        /// What this version does not have is a mistake to use, unless `capabilities` names it.
        /// Without a version, nothing is refused for this reason. SPIR-V, GLSL and DXIL then name the oldest version that is enough.
        version_major: u32,
        version_minor: u32,
        /// How constant buffers lie in memory, unless their type says it.
        constant_rules: slag_rules,
        /// The same for other buffers.
        storage_rules: slag_rules,
        /// To get a code for each entry point instead of one for all.
        separate: slag_bool,
        lines: slag_lines,
        /// If only the reflection is wanted.
        only_reflection: slag_bool,
        /// How the entry point is called in the code. Empty to keep its name where the language allows it.
        entry_name: slag_str,
        shifts: *const slag_shift,
        shift_count: usize,
        /// To bind the buffer with the loose parameters at `globals_set` and `globals_binding`. Metal has no sets, so only the binding counts there.
        has_globals_binding: slag_bool,
        globals_set: u32,
        globals_binding: u32,
        /// To look for a free descriptor set for bindless resources from `bindless_set` on.
        has_bindless_set: slag_bool,
        bindless_set: u32,
        /// Features of the device, such as `SPV_KHR_ray_query`. With any of them, what they lack is a mistake to use.
        capabilities: *const slag_str,
        capability_count: usize,
        /// To get a library of Direct3D even for a single entry point. One code of DXIL for several of them always is one.
        library: slag_bool,
        /// The compiler that gets the code may not fuse or reorder any arithmetic, as if all variables were `precise`.
        exact_arithmetic: slag_bool,
        line_files: slag_line_files,
        /// Parameters, and the members of constant buffers, are called as in the source where the language allows it.
        /// Otherwise every name has a number behind it, so that no name is a word of any language.
        keeps_names: slag_bool,
        /// HLSL gets the members of constant buffers without a struct around them, unless something takes the whole buffer.
        spreads_buffers: slag_bool,
        /// HLSL says where a parameter is bound only if the source does. The compiler of HLSL chooses the other places, which the reflection does not know.
        only_named_registers: slag_bool,
        /// The code also declares the parameters that nothing uses. DXIL has no place for them.
        keeps_parameters: slag_bool,
        /// Vertices for Vulkan and OpenGL get the position with the other sign in `y`, so that a viewport of Direct3D fits.
        /// Every stage before the fragment shader does it, so set it only for the last of them.
        turns_y: slag_bool,
        /// Fragment shaders for Vulkan and OpenGL read `w` of the position as in Direct3D, where it is not `1/w`.
        inverts_w: slag_bool,
        /// SPIR-V names the types and the semantics that the source has for parameters, as tools for reflection want it.
        tells_types: slag_bool,
        /// SPIR-V with `SLAG_LINES_FILES_AND_LINES` also has the texts of the files. With `SLAG_LINES_FULL` it always has them.
        has_sources: slag_bool,
        /// SPIR-V tells about its source only in a second module, which `slag_result_description` returns.
        separates_debug: slag_bool,
        /// The code has other names than the source, except for entry points and semantics, and tells nothing about the source, whatever `lines` says.
        /// The reflection still has the names of the source.
        hides_names: slag_bool,
        /// How many bytes apart the descriptors in the heaps of SPIR-V are. 0 stands for the size of a descriptor.
        resource_heap_stride: u32,
        sampler_heap_stride: u32,
        /// The descriptors of images and buffers are as far apart as the larger ones of both are large. Then `resource_heap_stride` has to be 0.
        has_unified_heap_stride: slag_bool,
        /// With `SLAG_INTERPRETER`, the format in whose place the program runs. A program that the format refuses is refused with the same messages. `slag_run` takes the cases of `__target_switch` for it, compares the threads of a group in the fours that its code forms, and lays out buffers by its rules. Push constants, `uniform` parameters of entry points, and buffers whose type names rules that the format ignores can still lie elsewhere than in its code. Direct3D forms other fours from shader model 6.6 on, and code in HLSL does not say for which one it is, so a host that compiles it for 6.6 or later has to set `version_major` and `version_minor` here too. One code of DXIL for several entry points has the shader model that all of them need together, but without `library` each of them is judged here in a code of its own and can form other fours, so a host that puts several entry points into one code of DXIL has to set `library` here too. The functions of the library can give other values than the code of the format. Without it the cases and the rules are those of a CPU.
        stands_for: slag_format,
    }
    /// One program, and what the host wants to have of it.
    slag_request {
        size: usize,
        modules: *const slag_module_desc,
        module_count: usize,
        /// Without any, all functions with a `[shader]` attribute are entry points.
        entries: *const slag_entry_desc,
        entry_count: usize,
        targets: *const slag_target_desc,
        target_count: usize,
        /// Folders in which to look for files after the one of the file that asks.
        search_paths: *const slag_str,
        search_path_count: usize,
        defines: *const slag_define,
        define_count: usize,
        /// The language version for sources that do not name one, such as 2026.
        language_version: u32,
        /// For matrices whose type does not say it.
        matrix_order: slag_matrix_order,
        /// Every source has been provided. Then one that is missing is a mistake, and nothing is asked for.
        is_complete: slag_bool,
        all_warnings_are_errors: slag_bool,
        /// The numbers of warnings that count as errors.
        errors: *const u32,
        error_count: usize,
        /// The numbers of warnings that are left out.
        hidden: *const u32,
        hidden_count: usize,
        /// How much work one call may do before it returns `SLAG_PAUSED`. Work is counted and not timed.
        work_per_call: u64,
        work_per_request: u64,
        /// How many bytes the session may hold while it works on the request, with the sources that it was given. Zero sets no limit.
        /// Text of a few lines can ask for any amount of memory, and a process that cannot get it ends.
        bytes_per_session: u64,
        conformances: *const slag_conformance_desc,
        conformance_count: usize,
        /// To get a note for each call that has to choose between several types when the program runs.
        reports_choices: slag_bool,
        /// Whatever the code can express may be used, and what the source says about capabilities does not count.
        ignores_capabilities: slag_bool,
        /// `&&` and `||` compute the second operand also when the first one decides the result.
        evaluates_both_operands: slag_bool,
        bit_packing: slag_bit_packing,
        /// The program can import modules of the library that may still change.
        allows_experimental_modules: slag_bool,
        /// The numbers of warnings that are shown although nobody sees them who does not ask for them.
        shown: *const u32,
        shown_count: usize,
        /// To get all warnings about what is often right.
        shows_pedantic_warnings: slag_bool,
        /// Leaves out the warnings about variables without a value, functions that can end without one, and shifts by too much.
        only_essential_checks: slag_bool,
        /// The version of a target for one language also limits the targets for others.
        restricts_capabilities: slag_bool,
        /// What happens to denormal numbers of each size. The interpreter follows it, SPIR-V says it, and DXIL says it for 32 bits.
        /// Languages with a text have no words for it, so there the compiler that gets the code has to be told.
        denormals_16: slag_denormals,
        denormals_32: slag_denormals,
        denormals_64: slag_denormals,
        /// To get a note for each function with a reverse derivative about what it keeps in memory until the way back.
        reports_kept_values: slag_bool,
        /// Warns where a value that can differ between threads is given to something that is `dynamic_uniform`.
        checks_uniformity: slag_bool,
        /// A shader can assign to what the host sets, if the source is HLSL. Each run changes a copy of its own.
        allows_assigned_parameters: slag_bool,
        /// An `enum` without `class` puts its cases into the scope around it.
        has_unscoped_enums: slag_bool,
        /// Methods of HLSL that do not say what they do with `this` may change it.
        has_mutating_methods: slag_bool,
        /// `<string name = "x";>` after the name of a variable has no meaning, as in older sources for effects.
        skips_annotations: slag_bool,
        /// Every interface and type can be used with `dyn`, whatever the version of the language says.
        allows_any_dyn: slag_bool,
        /// Images for which the source names no format have none, so SPIR-V and GLSL need a device that can use such images.
        /// Otherwise they get the only one that fits their texels, and GLSL also gets the usual one for texels of 32-bit floating-point numbers.
        leaves_formats_open: slag_bool,
        /// A block such as a `cbuffer` that names no variable is a variable with its own name. Its members are still visible beside it.
        has_named_blocks: slag_bool,
        /// A variable without an initial value starts with zeros, or with what its type says about its fields.
        /// This holds for the variables of functions, for `static` ones and for the fields that a constructor leaves out.
        zeroes_variables: slag_bool,
    }
    /// A source that the host has to look for.
    /// Provide the first candidate that exists, and say of those before it that they are absent.
    /// If none exists, say so of all.
    slag_missing {
        size: usize,
        /// The name as the source has it.
        written: slag_str,
        /// The file that asks for it. Empty if the request does.
        from: slag_str,
        need: slag_need,
        candidates: *const slag_str,
        candidate_count: usize,
        /// Another missing file comes before the line with this name, and what is in that one can make the line go away.
        /// If you have to wait for files, get this one ahead. Otherwise you can leave it out until it is asked for without this mark.
        is_guess: slag_bool,
    }
    /// A part of a file. Lines and columns start at 1, and columns count bytes. The end is after the last character.
    /// Without a file, the path is empty and all numbers are 0.
    slag_place {
        path: slag_str,
        line: u32,
        column: u32,
        end_line: u32,
        end_column: u32,
    }
    slag_label {
        place: slag_place,
        text: slag_str,
    }
    /// Replacing the text at the place removes the problem.
    /// The path and the lines are those of the file itself, whatever '#line' calls them.
    slag_fix {
        place: slag_place,
        replacement: slag_str,
    }
    slag_message {
        size: usize,
        severity: slag_severity,
        /// Such as `E30019`.
        code: slag_str,
        text: slag_str,
        /// The word or sign to which an editor goes.
        place: slag_place,
        /// First what has to change, then what it conflicts with.
        labels: *const slag_label,
        label_count: usize,
        notes: *const slag_label,
        note_count: usize,
        /// How to solve the problem.
        help: *const slag_str,
        help_count: usize,
        fixes: *const slag_fix,
        fix_count: usize,
        /// The positions of the targets for which it holds. None if it holds for all.
        targets: *const u32,
        target_count: usize,
        /// Everything as text for people, with lines of the source. Its columns count characters, as those of an editor do.
        page: slag_str,
        /// Everything as lines for programs, with fields that tabs separate. Its columns count characters, too.
        rows: slag_str,
    }
    /// How much of a space something takes up. The size is `SLAG_UNBOUNDED` if only the host knows it.
    slag_use {
        space: slag_space,
        count: u64,
    }
    /// A place in a space, counted from the start of what contains it.
    slag_offset {
        space: slag_space,
        set: u32,
        index: u64,
    }
    /// An argument of an attribute.
    slag_argument {
        kind: slag_argument_kind,
        integer: i64,
        number: f64,
        text: slag_str,
    }
    /// An attribute that the source declares.
    slag_attribute {
        name: slag_str,
        arguments: *const slag_argument,
        argument_count: usize,
    }
    /// A type, with where its parts are.
    slag_type {
        size: usize,
        kind: slag_type_kind,
        /// The name of a struct. Empty for others.
        name: slag_str,
        /// For numbers, vectors and matrices. A number has 1 row and 1 column.
        scalar: slag_scalar,
        rows: u32,
        columns: u32,
        matrix_order: slag_matrix_order,
        /// What arrays, buffers, textures, pointers and streams consist of or lead to.
        element: *const slag_type,
        /// How many elements an array has, or `SLAG_UNBOUNDED`.
        count: u64,
        /// The distance in bytes between elements, or between the parts of a vector or matrix.
        stride: u64,
        fields: *const *const slag_variable,
        field_count: usize,
        shape: slag_shape,
        is_array: slag_bool,
        is_multisampled: slag_bool,
        /// Used with a sampler that compares, or itself such a sampler.
        is_compared: slag_bool,
        access: slag_access,
        uses: *const slag_use,
        use_count: usize,
        /// In bytes.
        alignment: u32,
        /// For constant buffers and parameter blocks, where the buffer itself is bound.
        buffer: *const slag_variable,
        attributes: *const slag_attribute,
        attribute_count: usize,
        /// The types that a value of an interface can have.
        choices: *const slag_choice,
        choice_count: usize,
    }
    /// A type that a value of an interface can have.
    /// Such a value starts with a header of 16 bytes, which has the number as 32 bits at byte 8. What is inside comes after it.
    slag_choice {
        /// With the names of what is around it, such as `shapes::Circle`.
        name: slag_str,
        number: u32,
        /// How it lies there. NULL if no buffer has a value of the interface.
        r#type: *const slag_type,
    }
    /// A parameter, a field, or the result of an entry point.
    slag_variable {
        size: usize,
        /// Empty if it has none. What a struct inherits is a field called `$base`.
        name: slag_str,
        r#type: *const slag_type,
        /// For a parameter, these are its bindings.
        offsets: *const slag_offset,
        offset_count: usize,
        /// By which stages and the hardware know it.
        semantic: slag_str,
        semantic_index: u32,
        /// How texels are stored, such as `rgba8`.
        format: slag_str,
        attributes: *const slag_attribute,
        attribute_count: usize,
    }
    /// Parameters that belong together.
    slag_scope {
        parameters: *const *const slag_variable,
        parameter_count: usize,
        /// The buffer with those that are plain data. NULL if there are none.
        buffer: *const slag_variable,
    }
    /// A binding that the code of an entry point uses.
    slag_used {
        space: slag_space,
        set: u32,
        index: u32,
        count: u64,
    }
    slag_entry {
        size: usize,
        name: slag_str,
        stage: slag_stage,
        /// Threads in a group, for stages that have groups.
        /// 0 for a direction in which a specialization constant decides.
        threads: [u32; 3],
        /// The parameters that the host sets.
        scope: slag_scope,
        /// All parameters in the order of the source, also those that come from the stage before.
        parameters: *const *const slag_variable,
        parameter_count: usize,
        /// NULL if it returns nothing.
        result: *const slag_variable,
        used: *const slag_used,
        used_count: usize,
        /// It runs once for each sample, and not once for each pixel.
        runs_per_sample: slag_bool,
        attributes: *const slag_attribute,
        attribute_count: usize,
    }
    /// A text of which the program may know only a number.
    slag_hashed {
        text: slag_str,
        hash: u32,
    }
    /// The parameters of a program and where they are bound.
    slag_reflection {
        size: usize,
        /// The parameters that all entry points share.
        scope: slag_scope,
        entries: *const *const slag_entry,
        entry_count: usize,
        /// All texts in the code of the program, with what `getStringHash` gives for them.
        texts: *const slag_hashed,
        text_count: usize,
        /// The descriptor set for bindless resources, or `SLAG_ALL_SETS` if there is none.
        bindless_set: u32,
    }
    slag_sampler_desc {
        size: usize,
        min: slag_filter,
        mag: slag_filter,
        mip: slag_filter,
        /// For the three coordinates.
        address: [slag_address; 3],
        border: [f32; 4],
        compare: slag_compare,
        lod_bias: f32,
        min_lod: f32,
        /// 0 for no limit.
        max_lod: f32,
        max_anisotropy: u32,
    }
    /// Triangles or boxes with the same properties.
    slag_geometry_desc {
        size: usize,
        kind: slag_geometry_kind,
        /// The corners one after the other, each with three floats.
        corners: slag_bytes,
        /// A hit of a triangle counts without asking the shader.
        is_opaque: slag_bool,
    }
    /// What instances can show, any number of times.
    slag_model_desc {
        size: usize,
        geometries: *const slag_geometry_desc,
        geometry_count: usize,
    }
    slag_instance_desc {
        size: usize,
        /// Its position in the models of the scene.
        model: u32,
        /// What `InstanceID` gives. `InstanceIndex` gives the position of the instance.
        id: u32,
        /// From the space of the model to the world: three rows, whose fourth number is added. All zeros mean that nothing moves.
        transform: [f32; 12],
        /// A ray only meets instances that have one of the bits of its own mask. 0 counts as 0xff.
        mask: u32,
        /// What it adds to the number of the record with the shaders of a hit.
        record_offset: u32,
        opacity: slag_opacity,
        /// Rays that leave out one side of the triangles do not do so here.
        is_two_sided: slag_bool,
        /// The front of a triangle is where its corners go against the clock, and not with it.
        is_flipped: slag_bool,
    }
    /// The content of an acceleration structure.
    slag_scene_desc {
        size: usize,
        models: *const slag_model_desc,
        model_count: usize,
        instances: *const slag_instance_desc,
        instance_count: usize,
    }
    /// Something for a parameter, or for a part of one.
    slag_input {
        size: usize,
        kind: slag_input_kind,
        /// As in the source, such as `params.lights[2]`. `#n` is the parameter or field with position n, counted from 0.
        path: slag_str,
        /// What is there before the run. Texels come level by level, then layer by layer, slice by slice and row by row.
        data: slag_bytes,
        /// Where to copy what is there after the run, as much as there is room for. It may be the memory of `data`.
        output: *mut c_void,
        output_size: usize,
        /// The hidden counter of a structured buffer, before and after the run. NULL if it does not matter.
        counter: *mut u32,
        /// How texels are stored, such as `rgba8`. Not needed for a typed buffer.
        format: slag_str,
        shape: slag_shape,
        /// Of the largest level of a texture. 0 counts as 1, here and in the next three.
        width: u32,
        height: u32,
        depth: u32,
        /// A cube has six for each of its elements.
        layers: u32,
        levels: u32,
        samples: u32,
        /// Red, green and blue are stored in the curve of sRGB.
        is_srgb: slag_bool,
        /// NULL for a sampler with the values that zeros mean.
        sampler: *const slag_sampler_desc,
        /// For `SLAG_INPUT_TYPE`, a name as in `slag_choice`.
        type_name: slag_str,
        /// For `SLAG_INPUT_SCENE`.
        scene: *const slag_scene_desc,
    }
    slag_run_desc {
        size: usize,
        /// The positions of the target and the entry point in the request.
        target: u32,
        entry: u32,
        /// How many groups run along each axis. 0 counts as 1.
        groups: [u32; 3],
        inputs: *const slag_input,
        input_count: usize,
        /// After how much work to stop with `SLAG_LIMIT`.
        max_work: u64,
        /// How many bytes the values and variables of the threads may take, or 0 for 1 GiB. The run fails when it needs more.
        max_memory: u64,
        /// How many bytes `printf` may write, or 0 for 16 MiB. The run fails when it writes more.
        max_text: u64,
        /// Threads in a wave, or 0 for 32.
        wave_size: u32,
        /// To run the last thread first. A correct shader gives the same results.
        is_reversed: slag_bool,
        /// To run each wave alone until it reaches a barrier.
        is_by_wave: slag_bool,
    }
    slag_event {
        size: usize,
        kind: slag_event_kind,
        /// How often it happened.
        count: u64,
        /// Where it happened first.
        place: slag_place,
    }
}

/// A size that only the host knows.
pub const SLAG_UNBOUNDED: u64 = u64::MAX;
/// Instead of the number of a descriptor set.
pub const SLAG_ALL_SETS: u32 = u32::MAX;

/// A struct that the host fills in. It is made of zeros and its size.
///
/// # Safety
/// It starts with its size as a `usize`, and every bit pattern is a value.
pub unsafe trait FromHost: Copy {}
macro_rules! from_host {
    ($($name:ident)*) => { $(unsafe impl FromHost for $name {})* };
}
from_host! {
    slag_session_desc slag_module_desc slag_entry_desc slag_conformance_desc slag_target_desc slag_request slag_sampler_desc slag_geometry_desc slag_model_desc slag_instance_desc slag_scene_desc slag_input slag_run_desc
}
