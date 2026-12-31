/* The C interface of slag, which compiles Slang shaders.

   This file is made from the source of slag. Do not change it by hand.

   A host creates a session, provides sources, and calls 'slag_compile' with a request.
   slag never reads files and never calls the host. If a source is missing, the result says which one, and the host calls again.

   Set all structs to zero before you fill them in, and set 'size' to the size of the struct. Zero always means the default.
   Structs with a 'size' can grow in later versions. The others never change.
   Everything that a function takes is copied before it returns. */
#ifndef SLAG_H
#define SLAG_H

#include <stddef.h>
#include <stdint.h>
#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

/* A set of numbers with names. Swift gets a type for it, and in C and C++ it goes with every integer. */
#ifdef __swift__
#define SLAG_ENUM(type, name) typedef enum name : type name; enum name : type
#else
#define SLAG_ENUM(type, name) typedef type name; enum
#endif

/* A size that only the host knows. */
#define SLAG_UNBOUNDED UINT64_MAX
/* Instead of the number of a descriptor set. */
#define SLAG_ALL_SETS UINT32_MAX

/* What became of a call. */
SLAG_ENUM(int32_t, slag_status) {
	SLAG_OK = 0,
	/* The program has mistakes. The messages describe them. */
	SLAG_FAILED = 1,
	/* Provide what 'slag_result_missing' lists, and call again. */
	SLAG_NEED_SOURCE = 2,
	/* The work allowed for one call is done. Call again with the same request to go on. */
	SLAG_PAUSED = 3,
	/* The work allowed for the request is done, or the session would hold more bytes than it may. */
	SLAG_LIMIT = 4,
	/* The host made a mistake. The message of the result says which one. */
	SLAG_INVALID_ARGUMENT = 5,
	/* slag has a defect. The message of the result describes it. The session cannot be used any more. */
	SLAG_INTERNAL_ERROR = 6,
};

/* What is neither 0 nor 1 is a mistake. */
SLAG_ENUM(uint32_t, slag_bool) {
	SLAG_FALSE = 0,
	SLAG_TRUE = 1,
};

SLAG_ENUM(uint32_t, slag_language) {
	/* The file name decides: '.hlsl', the names of GLSL, or else Slang. */
	SLAG_LANGUAGE_FROM_NAME = 0,
	SLAG_LANGUAGE_SLANG = 1,
	SLAG_LANGUAGE_HLSL = 2,
	SLAG_LANGUAGE_GLSL = 3,
};

/* What to make of a program. */
SLAG_ENUM(uint32_t, slag_format) {
	/* Only messages. */
	SLAG_CHECK_ONLY = 0,
	SLAG_SPIRV = 1,
	SLAG_METAL = 2,
	SLAG_WGSL = 3,
	SLAG_HLSL = 4,
	SLAG_GLSL = 5,
	/* A program for 'slag_run'. It has no code. */
	SLAG_INTERPRETER = 6,
	/* A container for Direct3D 12, with the digest that it checks.
	   It has one entry point. Several entry points together make a library. */
	SLAG_DXIL = 7,
	/* The tokens of the files after preprocessing, as text. Nothing else is made of the program then.
	   The code with number 0 is that of the first file, and so on, without regard to entry points. */
	SLAG_PREPROCESSED = 8,
};

SLAG_ENUM(uint32_t, slag_stage) {
	/* The attribute of the function decides. */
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
	/* A node of a work graph. */
	SLAG_STAGE_NODE = 15,
};

SLAG_ENUM(uint32_t, slag_matrix_order) {
	/* Rows lie one after the other. */
	SLAG_ROW_MAJOR = 0,
	SLAG_COLUMN_MAJOR = 1,
};

/* How neighbouring fields of some bits, such as 'uint a : 3;', share an integer. */
SLAG_ENUM(uint32_t, slag_bit_packing) {
	/* The first field has the lowest bits, and fields with types of different sizes may share. */
	SLAG_PACKING_DENSE = 0,
	/* The first field has the lowest bits, and a type of another size starts a new integer. */
	SLAG_PACKING_MSVC = 1,
	/* As 'SLAG_PACKING_MSVC', but the first field has the highest bits. */
	SLAG_PACKING_MSVC_FROM_TOP = 2,
};

/* How data lies in a buffer. */
SLAG_ENUM(uint32_t, slag_rules) {
	/* Those that are usual for the target. */
	SLAG_RULES_DEFAULT = 0,
	SLAG_RULES_STD140 = 1,
	SLAG_RULES_STD430 = 2,
	/* Every number is aligned to its own size. */
	SLAG_RULES_SCALAR = 3,
	SLAG_RULES_D3D_CONSTANT_BUFFER = 4,
	/* As 'SLAG_RULES_SCALAR', but the size of a struct is a multiple of its alignment. */
	SLAG_RULES_D3D_STRUCTURED_BUFFER = 5,
	SLAG_RULES_METAL = 6,
	SLAG_RULES_WGSL = 7,
	SLAG_RULES_C = 8,
};

/* How much the code tells about its source. */
SLAG_ENUM(uint32_t, slag_lines) {
	SLAG_LINES_NONE = 0,
	SLAG_LINES_FILES_AND_LINES = 1,
	/* Also the texts of the files, functions and variables, where the language has a form for them. */
	SLAG_LINES_FULL = 2,
};

/* How '#line' names a file. */
SLAG_ENUM(uint32_t, slag_line_files) {
	/* As every compiler of the language takes it. */
	SLAG_LINE_FILES_USUAL = 0,
	/* By its name. A compiler of GLSL needs an extension for that. */
	SLAG_LINE_FILES_NAMES = 1,
	/* By a number, as in GLSL. Compilers of the other languages do not take it. */
	SLAG_LINE_FILES_NUMBERS = 2,
};

/* What happens to numbers closer to zero than the smallest one with all of its digits. */
SLAG_ENUM(uint32_t, slag_denormals) {
	/* What the device likes best. */
	SLAG_DENORMALS_ANY = 0,
	SLAG_DENORMALS_PRESERVE = 1,
	/* Arithmetic takes them for zero and gives zero in their place. */
	SLAG_DENORMALS_FLUSH = 2,
};

SLAG_ENUM(uint32_t, slag_need) {
	/* The request names the file. */
	SLAG_NEED_MAIN = 0,
	SLAG_NEED_INCLUDE = 1,
	SLAG_NEED_IMPORT = 2,
	/* '__include', a further file of the same module. */
	SLAG_NEED_PART = 3,
};

SLAG_ENUM(uint32_t, slag_severity) {
	SLAG_NOTE = 0,
	SLAG_WARNING = 1,
	SLAG_ERROR = 2,
};

/* What bindings and sizes count. */
SLAG_ENUM(uint32_t, slag_space) {
	/* Bytes of a buffer. */
	SLAG_SPACE_BYTES = 0,
	/* Vulkan and WebGPU: bindings of a descriptor set or bind group. */
	SLAG_SPACE_DESCRIPTOR = 1,
	/* Direct3D: registers 'b', 't', 'u' and 's'. The set is the register space.
	   With 'shifts' they also occur on Vulkan and WebGPU, where each one is the descriptor with the same set and number. */
	SLAG_SPACE_B_REGISTER = 2,
	SLAG_SPACE_T_REGISTER = 3,
	SLAG_SPACE_U_REGISTER = 4,
	SLAG_SPACE_S_REGISTER = 5,
	SLAG_SPACE_METAL_BUFFER = 6,
	SLAG_SPACE_METAL_TEXTURE = 7,
	SLAG_SPACE_METAL_SAMPLER = 8,
	/* Members of a Metal argument buffer. */
	SLAG_SPACE_METAL_ARGUMENT = 9,
	SLAG_SPACE_PUSH_CONSTANT = 10,
	SLAG_SPACE_SHADER_RECORD = 11,
	SLAG_SPACE_INPUT_ATTACHMENT = 12,
	/* Whole descriptor sets, bind groups or register spaces. */
	SLAG_SPACE_SET = 13,
	/* How many sets to add to those of everything inside. */
	SLAG_SPACE_FIRST_SET = 14,
	/* Locations of what comes from the stage before. */
	SLAG_SPACE_INPUT = 15,
	SLAG_SPACE_OUTPUT = 16,
	SLAG_SPACE_SPECIALIZATION_CONSTANT = 17,
	SLAG_SPACE_RAY_PAYLOAD = 18,
	SLAG_SPACE_HIT_ATTRIBUTE = 19,
	SLAG_SPACE_CALLABLE_PAYLOAD = 20,
	/* Values of interfaces whose type a request can fix, in the order of 'arguments'. */
	SLAG_SPACE_INTERFACE_TYPE = 21,
	SLAG_SPACE_INTERFACE_VALUE = 22,
};

SLAG_ENUM(uint32_t, slag_type_kind) {
	/* Something that has no layout, such as the result of a function without one. */
	SLAG_TYPE_NONE = 0,
	SLAG_TYPE_SCALAR = 1,
	SLAG_TYPE_VECTOR = 2,
	SLAG_TYPE_MATRIX = 3,
	SLAG_TYPE_ARRAY = 4,
	SLAG_TYPE_STRUCT = 5,
	SLAG_TYPE_CONSTANT_BUFFER = 6,
	/* A constant buffer together with the resources of its struct. */
	SLAG_TYPE_PARAMETER_BLOCK = 7,
	SLAG_TYPE_STRUCTURED_BUFFER = 8,
	/* 'ByteAddressBuffer' and its relatives. */
	SLAG_TYPE_RAW_BUFFER = 9,
	/* Also typed buffers, whose shape is 'SLAG_SHAPE_BUFFER'. */
	SLAG_TYPE_TEXTURE = 10,
	SLAG_TYPE_SAMPLER = 11,
	/* A texture and its sampler in one parameter. */
	SLAG_TYPE_TEXTURE_AND_SAMPLER = 12,
	SLAG_TYPE_ACCELERATION_STRUCTURE = 13,
	SLAG_TYPE_POINTER = 14,
	/* The vertices that a geometry shader writes. */
	SLAG_TYPE_STREAM = 15,
	/* Something else. 'name' says what. */
	SLAG_TYPE_OTHER = 16,
	/* A value of an interface. 'choices' says which types it can have. */
	SLAG_TYPE_INTERFACE = 17,
};

SLAG_ENUM(uint32_t, slag_scalar) {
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
};

SLAG_ENUM(uint32_t, slag_shape) {
	SLAG_SHAPE_NONE = 0,
	SLAG_SHAPE_1D = 1,
	SLAG_SHAPE_2D = 2,
	SLAG_SHAPE_3D = 3,
	SLAG_SHAPE_CUBE = 4,
	/* A row of texels without mip levels. */
	SLAG_SHAPE_BUFFER = 5,
	/* What an earlier subpass has written for the pixel. */
	SLAG_SHAPE_SUBPASS = 6,
};

SLAG_ENUM(uint32_t, slag_access) {
	SLAG_ACCESS_READ = 0,
	SLAG_ACCESS_READ_WRITE = 1,
	SLAG_ACCESS_WRITE = 2,
	SLAG_ACCESS_ORDERED = 3,
	SLAG_ACCESS_APPEND = 4,
	SLAG_ACCESS_CONSUME = 5,
	/* A texture that notes the most detailed level that each region of another one needed. */
	SLAG_ACCESS_MIN_MIP = 6,
	/* A texture that notes which regions of which levels of another one were used. */
	SLAG_ACCESS_MIP_REGION = 7,
};

SLAG_ENUM(uint32_t, slag_argument_kind) {
	SLAG_ARGUMENT_OTHER = 0,
	SLAG_ARGUMENT_INTEGER = 1,
	SLAG_ARGUMENT_NUMBER = 2,
	SLAG_ARGUMENT_TEXT = 3,
};

/* What the host gives to a program that runs in the interpreter. */
SLAG_ENUM(uint32_t, slag_input_kind) {
	/* Bytes that go to a place, such as a field of a constant buffer, or the value of a specialization constant. */
	SLAG_INPUT_DATA = 0,
	/* A buffer. If the parameter is a pointer, it points to the buffer. */
	SLAG_INPUT_BUFFER = 1,
	SLAG_INPUT_TEXTURE = 2,
	SLAG_INPUT_SAMPLER = 3,
	/* The type of a value of an interface. Later paths then lead to what is in a value of that type. */
	SLAG_INPUT_TYPE = 4,
	/* What rays can hit, for an acceleration structure. */
	SLAG_INPUT_SCENE = 5,
};

SLAG_ENUM(uint32_t, slag_geometry_kind) {
	/* Three corners for each. */
	SLAG_GEOMETRY_TRIANGLES = 0,
	/* The smallest and the largest corner of each. The shader finds out what is inside. */
	SLAG_GEOMETRY_BOXES = 1,
};

/* What an instance says about hits that count without asking the shader. */
SLAG_ENUM(uint32_t, slag_opacity) {
	/* The geometries of the model decide. */
	SLAG_OPACITY_OF_MODEL = 0,
	SLAG_OPACITY_OPAQUE = 1,
	SLAG_OPACITY_NOT_OPAQUE = 2,
};

SLAG_ENUM(uint32_t, slag_filter) {
	SLAG_FILTER_NEAREST = 0,
	SLAG_FILTER_LINEAR = 1,
};

/* What a coordinate outside of 0 to 1 means. */
SLAG_ENUM(uint32_t, slag_address) {
	SLAG_ADDRESS_WRAP = 0,
	SLAG_ADDRESS_MIRROR = 1,
	SLAG_ADDRESS_CLAMP = 2,
	SLAG_ADDRESS_BORDER = 3,
	SLAG_ADDRESS_MIRROR_ONCE = 4,
};

SLAG_ENUM(uint32_t, slag_compare) {
	SLAG_COMPARE_NEVER = 0,
	SLAG_COMPARE_LESS = 1,
	SLAG_COMPARE_EQUAL = 2,
	SLAG_COMPARE_LESS_EQUAL = 3,
	SLAG_COMPARE_GREATER = 4,
	SLAG_COMPARE_NOT_EQUAL = 5,
	SLAG_COMPARE_GREATER_EQUAL = 6,
	SLAG_COMPARE_ALWAYS = 7,
};

/* Something that a shader should not do. The interpreter goes on with a fixed result, but a GPU may do something else. */
SLAG_ENUM(uint32_t, slag_event_kind) {
	SLAG_EVENT_READ_OUTSIDE = 0,
	SLAG_EVENT_WRITE_OUTSIDE = 1,
	/* Nothing is bound to a resource that is used. */
	SLAG_EVENT_MISSING_RESOURCE = 2,
	/* The language does not say what happens.
	   Something was read before it was written, a floating-point number became an integer that cannot hold it, the lower limit of a 'clamp' is above the upper one, or a place in a raw buffer is no multiple of the size of what is there. */
	SLAG_EVENT_UNDEFINED = 3,
	SLAG_EVENT_DIVISION_BY_ZERO = 4,
	/* Only some threads of a group reached a barrier. */
	SLAG_EVENT_SPLIT_BARRIER = 5,
	SLAG_EVENT_UNREACHABLE = 6,
};

/* Keeps the sources that the host provides, and what has been found out about them.
   A session belongs to one thread at a time. Create one for each thread to compile in parallel.
   A thread that calls these functions needs a stack of 512 KiB. With less, a source with deep nesting can end the whole process. */
typedef struct slag_session slag_session;

/* What came out of a call. A result does not change, and it can be used on any thread and after the session is gone. */
typedef struct slag_result slag_result;

typedef struct slag_str slag_str;
typedef struct slag_bytes slag_bytes;
typedef struct slag_define slag_define;
typedef struct slag_session_desc slag_session_desc;
typedef struct slag_module_desc slag_module_desc;
typedef struct slag_entry_desc slag_entry_desc;
typedef struct slag_conformance_desc slag_conformance_desc;
typedef struct slag_shift slag_shift;
typedef struct slag_target_desc slag_target_desc;
typedef struct slag_request slag_request;
typedef struct slag_missing slag_missing;
typedef struct slag_place slag_place;
typedef struct slag_label slag_label;
typedef struct slag_fix slag_fix;
typedef struct slag_message slag_message;
typedef struct slag_use slag_use;
typedef struct slag_offset slag_offset;
typedef struct slag_argument slag_argument;
typedef struct slag_attribute slag_attribute;
typedef struct slag_type slag_type;
typedef struct slag_choice slag_choice;
typedef struct slag_variable slag_variable;
typedef struct slag_scope slag_scope;
typedef struct slag_used slag_used;
typedef struct slag_entry slag_entry;
typedef struct slag_hashed slag_hashed;
typedef struct slag_reflection slag_reflection;
typedef struct slag_sampler_desc slag_sampler_desc;
typedef struct slag_geometry_desc slag_geometry_desc;
typedef struct slag_model_desc slag_model_desc;
typedef struct slag_instance_desc slag_instance_desc;
typedef struct slag_scene_desc slag_scene_desc;
typedef struct slag_input slag_input;
typedef struct slag_run_desc slag_run_desc;
typedef struct slag_event slag_event;

/* Text in UTF-8. What slag returns also ends with a NUL byte that 'size' does not count. */
struct slag_str {
	const char* data;
	size_t size;
};

/* What slag returns also ends with a NUL byte that 'size' does not count. */
struct slag_bytes {
	const void* data;
	size_t size;
};

struct slag_define {
	slag_str name;
	slag_str value;
};

struct slag_session_desc {
	size_t size;
};

/* One translation unit. Its files make up one module. */
struct slag_module_desc {
	size_t size;
	/* Empty to use the name that the source gives, or that of the first file. */
	slag_str name;
	const slag_str* files;
	size_t file_count;
	slag_language language;
	/* The types of the values of interfaces in the parameters outside of functions, in the order of the source.
	   '__Dynamic' stands for one that is only known when the program runs. Without any, all are like that. */
	const slag_str* arguments;
	size_t argument_count;
};

struct slag_entry_desc {
	size_t size;
	/* The position of the module in the request. */
	uint32_t module;
	slag_stage stage;
	/* The name of the function, with its generic arguments if it has any, such as 'shade<Metal>'. */
	slag_str name;
	/* The generic arguments if the name has none, then the types of the values of interfaces in the parameters. */
	const slag_str* arguments;
	size_t argument_count;
};

/* A type that the host puts into values of an interface. The program may never do that itself, and then it does not know the type. */
struct slag_conformance_desc {
	size_t size;
	/* The position of the module in the request, from which the names are seen. */
	uint32_t module;
	slag_str type;
	slag_str interface_name;
	/* To choose what the header of a value has for the type. Otherwise the types of an interface get the numbers from 0 on that are left. */
	slag_bool has_number;
	uint32_t number;
};

/* Adds a number to the bindings that come from one kind of Direct3D register. A negative one makes them smaller.
   In Metal, buffers move with 'b', textures with 't' and samplers with 's'. */
struct slag_shift {
	/* One of the four kinds of registers. */
	slag_space space;
	/* The descriptor set, or 'SLAG_ALL_SETS'. */
	uint32_t set;
	int32_t by;
};

struct slag_target_desc {
	size_t size;
	slag_format format;
	/* The newest version that the code may need, such as 1 and 3 for SPIR-V 1.3. For HLSL and DXIL it is the shader model.
	   What this version does not have is a mistake to use, unless 'capabilities' names it.
	   Without a version, nothing is refused for this reason. SPIR-V, GLSL and DXIL then name the oldest version that is enough. */
	uint32_t version_major;
	uint32_t version_minor;
	/* How constant buffers lie in memory, unless their type says it. */
	slag_rules constant_rules;
	/* The same for other buffers. */
	slag_rules storage_rules;
	/* To get a code for each entry point instead of one for all. */
	slag_bool separate;
	slag_lines lines;
	/* If only the reflection is wanted. */
	slag_bool only_reflection;
	/* How the entry point is called in the code. Empty to keep its name where the language allows it. */
	slag_str entry_name;
	const slag_shift* shifts;
	size_t shift_count;
	/* To bind the buffer with the loose parameters at 'globals_set' and 'globals_binding'. Metal has no sets, so only the binding counts there. */
	slag_bool has_globals_binding;
	uint32_t globals_set;
	uint32_t globals_binding;
	/* To look for a free descriptor set for bindless resources from 'bindless_set' on. */
	slag_bool has_bindless_set;
	uint32_t bindless_set;
	/* Features of the device, such as 'SPV_KHR_ray_query'. With any of them, what they lack is a mistake to use. */
	const slag_str* capabilities;
	size_t capability_count;
	/* To get a library of Direct3D even for a single entry point. One code of DXIL for several of them always is one. */
	slag_bool library;
	/* The compiler that gets the code may not fuse or reorder any arithmetic, as if all variables were 'precise'. */
	slag_bool exact_arithmetic;
	slag_line_files line_files;
	/* Parameters, and the members of constant buffers, are called as in the source where the language allows it.
	   Otherwise every name has a number behind it, so that no name is a word of any language. */
	slag_bool keeps_names;
	/* HLSL gets the members of constant buffers without a struct around them, unless something takes the whole buffer. */
	slag_bool spreads_buffers;
	/* HLSL says where a parameter is bound only if the source does. The compiler of HLSL chooses the other places, which the reflection does not know. */
	slag_bool only_named_registers;
	/* The code also declares the parameters that nothing uses. DXIL has no place for them. */
	slag_bool keeps_parameters;
	/* Vertices for Vulkan and OpenGL get the position with the other sign in 'y', so that a viewport of Direct3D fits.
	   Every stage before the fragment shader does it, so set it only for the last of them. */
	slag_bool turns_y;
	/* Fragment shaders for Vulkan and OpenGL read 'w' of the position as in Direct3D, where it is not '1/w'. */
	slag_bool inverts_w;
	/* SPIR-V names the types and the semantics that the source has for parameters, as tools for reflection want it. */
	slag_bool tells_types;
	/* SPIR-V with 'SLAG_LINES_FILES_AND_LINES' also has the texts of the files. With 'SLAG_LINES_FULL' it always has them. */
	slag_bool has_sources;
	/* SPIR-V tells about its source only in a second module, which 'slag_result_description' returns. */
	slag_bool separates_debug;
	/* The code has other names than the source, except for entry points and semantics, and tells nothing about the source, whatever 'lines' says.
	   The reflection still has the names of the source. */
	slag_bool hides_names;
	/* How many bytes apart the descriptors in the heaps of SPIR-V are. 0 stands for the size of a descriptor. */
	uint32_t resource_heap_stride;
	uint32_t sampler_heap_stride;
	/* The descriptors of images and buffers are as far apart as the larger ones of both are large. Then 'resource_heap_stride' has to be 0. */
	slag_bool has_unified_heap_stride;
	/* With 'SLAG_INTERPRETER', the format in whose place the program runs. A program that the format refuses is refused with the same messages. 'slag_run' takes the cases of '__target_switch' for it, compares the threads of a group in the fours that its code forms, and buffers and parameters have their bytes where the code of the format reads them, except for a 'DescriptorHandle' of Metal or SPIR-V and what follows it. Direct3D forms other fours from shader model 6.6 on, and code in HLSL does not say for which one it is, so a host that compiles it for 6.6 or later has to set 'version_major' and 'version_minor' here too. One code of DXIL for several entry points has the shader model that all of them need together, but without 'library' each of them is judged here in a code of its own and can form other fours, so a host that puts several entry points into one code of DXIL has to set 'library' here too. The functions of the library can give other values than the code of the format. Without it the cases and the rules are those of a CPU. */
	slag_format stands_for;
};

/* One program, and what the host wants to have of it. */
struct slag_request {
	size_t size;
	const slag_module_desc* modules;
	size_t module_count;
	/* Without any, all functions with a '[shader]' attribute are entry points. */
	const slag_entry_desc* entries;
	size_t entry_count;
	const slag_target_desc* targets;
	size_t target_count;
	/* Folders in which to look for files after the one of the file that asks. */
	const slag_str* search_paths;
	size_t search_path_count;
	const slag_define* defines;
	size_t define_count;
	/* The language version for sources that do not name one, such as 2026. */
	uint32_t language_version;
	/* For matrices whose type does not say it. */
	slag_matrix_order matrix_order;
	/* Every source has been provided. Then one that is missing is a mistake, and nothing is asked for. */
	slag_bool is_complete;
	slag_bool all_warnings_are_errors;
	/* The numbers of warnings that count as errors. */
	const uint32_t* errors;
	size_t error_count;
	/* The numbers of warnings that are left out. */
	const uint32_t* hidden;
	size_t hidden_count;
	/* How much work one call may do before it returns 'SLAG_PAUSED'. Work is counted and not timed. */
	uint64_t work_per_call;
	uint64_t work_per_request;
	/* How many bytes the session may hold while it works on the request, with the sources that it was given. Zero sets no limit.
	   Text of a few lines can ask for any amount of memory, and a process that cannot get it ends. */
	uint64_t bytes_per_session;
	const slag_conformance_desc* conformances;
	size_t conformance_count;
	/* To get a note for each call that has to choose between several types when the program runs. */
	slag_bool reports_choices;
	/* Whatever the code can express may be used, and what the source says about capabilities does not count. */
	slag_bool ignores_capabilities;
	/* '&&' and '||' compute the second operand also when the first one decides the result. */
	slag_bool evaluates_both_operands;
	slag_bit_packing bit_packing;
	/* The program can import modules of the library that may still change. */
	slag_bool allows_experimental_modules;
	/* The numbers of warnings that are shown although nobody sees them who does not ask for them. */
	const uint32_t* shown;
	size_t shown_count;
	/* To get all warnings about what is often right. */
	slag_bool shows_pedantic_warnings;
	/* Leaves out the warnings about variables without a value, functions that can end without one, and shifts by too much. */
	slag_bool only_essential_checks;
	/* The version of a target for one language also limits the targets for others. */
	slag_bool restricts_capabilities;
	/* What happens to denormal numbers of each size. The interpreter follows it, SPIR-V says it, and DXIL says it for 32 bits.
	   Languages with a text have no words for it, so there the compiler that gets the code has to be told. */
	slag_denormals denormals_16;
	slag_denormals denormals_32;
	slag_denormals denormals_64;
	/* To get a note for each function with a reverse derivative about what it keeps in memory until the way back. */
	slag_bool reports_kept_values;
	/* Warns where a value that can differ between threads is given to something that is 'dynamic_uniform'. */
	slag_bool checks_uniformity;
	/* A shader can assign to what the host sets, if the source is HLSL. Each run changes a copy of its own. */
	slag_bool allows_assigned_parameters;
	/* An 'enum' without 'class' puts its cases into the scope around it. */
	slag_bool has_unscoped_enums;
	/* Methods of HLSL that do not say what they do with 'this' may change it. */
	slag_bool has_mutating_methods;
	/* '<string name = "x";>' after the name of a variable has no meaning, as in older sources for effects. */
	slag_bool skips_annotations;
	/* Every interface and type can be used with 'dyn', whatever the version of the language says. */
	slag_bool allows_any_dyn;
	/* Images for which the source names no format have none, so SPIR-V and GLSL need a device that can use such images.
	   Otherwise they get the only one that fits their texels, and GLSL also gets the usual one for texels of 32-bit floating-point numbers. */
	slag_bool leaves_formats_open;
	/* A block such as a 'cbuffer' that names no variable is a variable with its own name. Its members are still visible beside it. */
	slag_bool has_named_blocks;
	/* A variable without an initial value starts with zeros, or with what its type says about its fields.
	   This holds for the variables of functions, for 'static' ones and for the fields that a constructor leaves out. */
	slag_bool zeroes_variables;
};

/* A source that the host has to look for.
   Provide the first candidate that exists, and say of those before it that they are absent.
   If none exists, say so of all. */
struct slag_missing {
	size_t size;
	/* The name as the source has it. */
	slag_str written;
	/* The file that asks for it. Empty if the request does. */
	slag_str from;
	slag_need need;
	const slag_str* candidates;
	size_t candidate_count;
	/* Another missing file comes before the line with this name, and what is in that one can make the line go away.
	   If you have to wait for files, get this one ahead. Otherwise you can leave it out until it is asked for without this mark. */
	slag_bool is_guess;
};

/* A part of a file. Lines and columns start at 1, and columns count bytes. The end is after the last character.
   Without a file, the path is empty and all numbers are 0. */
struct slag_place {
	slag_str path;
	uint32_t line;
	uint32_t column;
	uint32_t end_line;
	uint32_t end_column;
};

struct slag_label {
	slag_place place;
	slag_str text;
};

/* Replacing the text at the place removes the problem.
   The path and the lines are those of the file itself, whatever '#line' calls them. */
struct slag_fix {
	slag_place place;
	slag_str replacement;
};

struct slag_message {
	size_t size;
	slag_severity severity;
	/* Such as 'E30019'. */
	slag_str code;
	slag_str text;
	/* The word or sign to which an editor goes. */
	slag_place place;
	/* First what has to change, then what it conflicts with. */
	const slag_label* labels;
	size_t label_count;
	const slag_label* notes;
	size_t note_count;
	/* How to solve the problem. */
	const slag_str* help;
	size_t help_count;
	const slag_fix* fixes;
	size_t fix_count;
	/* The positions of the targets for which it holds. None if it holds for all. */
	const uint32_t* targets;
	size_t target_count;
	/* Everything as text for people, with lines of the source. Its columns count characters, as those of an editor do. */
	slag_str page;
	/* Everything as lines for programs, with fields that tabs separate. Its columns count characters, too. */
	slag_str rows;
};

/* How much of a space something takes up. The size is 'SLAG_UNBOUNDED' if only the host knows it. */
struct slag_use {
	slag_space space;
	uint64_t count;
};

/* A place in a space, counted from the start of what contains it. */
struct slag_offset {
	slag_space space;
	uint32_t set;
	uint64_t index;
};

/* An argument of an attribute. */
struct slag_argument {
	slag_argument_kind kind;
	int64_t integer;
	double number;
	slag_str text;
};

/* An attribute that the source declares. */
struct slag_attribute {
	slag_str name;
	const slag_argument* arguments;
	size_t argument_count;
};

/* A type, with where its parts are. */
struct slag_type {
	size_t size;
	slag_type_kind kind;
	/* The name of a struct. Empty for others. */
	slag_str name;
	/* For numbers, vectors and matrices. A number has 1 row and 1 column. */
	slag_scalar scalar;
	uint32_t rows;
	uint32_t columns;
	slag_matrix_order matrix_order;
	/* What arrays, buffers, textures, pointers and streams consist of or lead to. */
	const slag_type* element;
	/* How many elements an array has, or 'SLAG_UNBOUNDED'. */
	uint64_t count;
	/* The distance in bytes between elements, or between the parts of a vector or matrix. */
	uint64_t stride;
	const slag_variable* const* fields;
	size_t field_count;
	slag_shape shape;
	slag_bool is_array;
	slag_bool is_multisampled;
	/* Used with a sampler that compares, or itself such a sampler. */
	slag_bool is_compared;
	slag_access access;
	const slag_use* uses;
	size_t use_count;
	/* In bytes. */
	uint32_t alignment;
	/* For constant buffers and parameter blocks, where the buffer itself is bound. */
	const slag_variable* buffer;
	const slag_attribute* attributes;
	size_t attribute_count;
	/* The types that a value of an interface can have. */
	const slag_choice* choices;
	size_t choice_count;
};

/* A type that a value of an interface can have.
   Such a value starts with a header of 16 bytes, which has the number as 32 bits at byte 8. What is inside comes after it. */
struct slag_choice {
	/* With the names of what is around it, such as 'shapes::Circle'. */
	slag_str name;
	uint32_t number;
	/* How it lies there. NULL if no buffer has a value of the interface. */
	const slag_type* type;
};

/* A parameter, a field, or the result of an entry point. */
struct slag_variable {
	size_t size;
	/* Empty if it has none. What a struct inherits is a field called '$base'. */
	slag_str name;
	const slag_type* type;
	/* For a parameter, these are its bindings. */
	const slag_offset* offsets;
	size_t offset_count;
	/* By which stages and the hardware know it. */
	slag_str semantic;
	uint32_t semantic_index;
	/* How texels are stored, such as 'rgba8'. */
	slag_str format;
	const slag_attribute* attributes;
	size_t attribute_count;
};

/* Parameters that belong together. */
struct slag_scope {
	const slag_variable* const* parameters;
	size_t parameter_count;
	/* The buffer with those that are plain data. NULL if there are none. */
	const slag_variable* buffer;
};

/* A binding that the code of an entry point uses. */
struct slag_used {
	slag_space space;
	uint32_t set;
	uint32_t index;
	uint64_t count;
};

struct slag_entry {
	size_t size;
	slag_str name;
	slag_stage stage;
	/* Threads in a group, for stages that have groups.
	   0 for a direction in which a specialization constant decides. */
	uint32_t threads[3];
	/* The parameters that the host sets. */
	slag_scope scope;
	/* All parameters in the order of the source, also those that come from the stage before. */
	const slag_variable* const* parameters;
	size_t parameter_count;
	/* NULL if it returns nothing. */
	const slag_variable* result;
	const slag_used* used;
	size_t used_count;
	/* It runs once for each sample, and not once for each pixel. */
	slag_bool runs_per_sample;
	const slag_attribute* attributes;
	size_t attribute_count;
};

/* A text of which the program may know only a number. */
struct slag_hashed {
	slag_str text;
	uint32_t hash;
};

/* The parameters of a program and where they are bound. */
struct slag_reflection {
	size_t size;
	/* The parameters that all entry points share. */
	slag_scope scope;
	const slag_entry* const* entries;
	size_t entry_count;
	/* All texts in the code of the program, with what 'getStringHash' gives for them. */
	const slag_hashed* texts;
	size_t text_count;
	/* The descriptor set for bindless resources, or 'SLAG_ALL_SETS' if there is none. */
	uint32_t bindless_set;
};

struct slag_sampler_desc {
	size_t size;
	slag_filter min;
	slag_filter mag;
	slag_filter mip;
	/* For the three coordinates. */
	slag_address address[3];
	float border[4];
	slag_compare compare;
	float lod_bias;
	float min_lod;
	/* 0 for no limit. */
	float max_lod;
	uint32_t max_anisotropy;
};

/* Triangles or boxes with the same properties. */
struct slag_geometry_desc {
	size_t size;
	slag_geometry_kind kind;
	/* The corners one after the other, each with three floats. */
	slag_bytes corners;
	/* A hit of a triangle counts without asking the shader. */
	slag_bool is_opaque;
};

/* What instances can show, any number of times. */
struct slag_model_desc {
	size_t size;
	const slag_geometry_desc* geometries;
	size_t geometry_count;
};

struct slag_instance_desc {
	size_t size;
	/* Its position in the models of the scene. */
	uint32_t model;
	/* What 'InstanceID' gives. 'InstanceIndex' gives the position of the instance. */
	uint32_t id;
	/* From the space of the model to the world: three rows, whose fourth number is added. All zeros mean that nothing moves. */
	float transform[12];
	/* A ray only meets instances that have one of the bits of its own mask. 0 counts as 0xff. */
	uint32_t mask;
	/* What it adds to the number of the record with the shaders of a hit. */
	uint32_t record_offset;
	slag_opacity opacity;
	/* Rays that leave out one side of the triangles do not do so here. */
	slag_bool is_two_sided;
	/* The front of a triangle is where its corners go against the clock, and not with it. */
	slag_bool is_flipped;
};

/* The content of an acceleration structure. */
struct slag_scene_desc {
	size_t size;
	const slag_model_desc* models;
	size_t model_count;
	const slag_instance_desc* instances;
	size_t instance_count;
};

/* Something for a parameter, or for a part of one. */
struct slag_input {
	size_t size;
	slag_input_kind kind;
	/* As in the source, such as 'params.lights[2]'. '#n' is the parameter or field with position n, counted from 0. */
	slag_str path;
	/* What is there before the run. Texels come level by level, then layer by layer, slice by slice and row by row. */
	slag_bytes data;
	/* Where to copy what is there after the run, as much as there is room for. It may be the memory of 'data'. */
	void* output;
	size_t output_size;
	/* The hidden counter of a structured buffer, before and after the run. NULL if it does not matter. */
	uint32_t* counter;
	/* How texels are stored, such as 'rgba8'. Not needed for a typed buffer. */
	slag_str format;
	slag_shape shape;
	/* Of the largest level of a texture. 0 counts as 1, here and in the next three. */
	uint32_t width;
	uint32_t height;
	uint32_t depth;
	/* A cube has six for each of its elements. */
	uint32_t layers;
	uint32_t levels;
	uint32_t samples;
	/* Red, green and blue are stored in the curve of sRGB. */
	slag_bool is_srgb;
	/* NULL for a sampler with the values that zeros mean. */
	const slag_sampler_desc* sampler;
	/* For 'SLAG_INPUT_TYPE', a name as in 'slag_choice'. */
	slag_str type_name;
	/* For 'SLAG_INPUT_SCENE'. */
	const slag_scene_desc* scene;
};

struct slag_run_desc {
	size_t size;
	/* The positions of the target and the entry point in the request. */
	uint32_t target;
	uint32_t entry;
	/* How many groups run along each axis. 0 counts as 1. */
	uint32_t groups[3];
	const slag_input* inputs;
	size_t input_count;
	/* After how much work to stop with 'SLAG_LIMIT'. */
	uint64_t max_work;
	/* How many bytes the values and variables of the threads may take, or 0 for 1 GiB. The run fails when it needs more. */
	uint64_t max_memory;
	/* How many bytes 'printf' may write, or 0 for 16 MiB. The run fails when it writes more. */
	uint64_t max_text;
	/* Threads in a wave, or 0 for 32. */
	uint32_t wave_size;
	/* To run the last thread first. A correct shader gives the same results. */
	slag_bool is_reversed;
	/* To run each wave alone until it reaches a barrier. */
	slag_bool is_by_wave;
};

struct slag_event {
	size_t size;
	slag_event_kind kind;
	/* How often it happened. */
	uint64_t count;
	/* Where it happened first. */
	slag_place place;
};

/* The version of the library: 1002003 for 1.2.3. */
uint32_t slag_version(void);

/* 1 if this build of the library knows the format, or else 0. */
uint32_t slag_has_format(slag_format format);

/* 'desc' can be NULL. Sessions take little to create, so a host can use one for a single request. */
slag_status slag_session_create(const slag_session_desc* desc, slag_session** out);

/* NULL is fine, here and in 'slag_result_destroy'. */
void slag_session_destroy(slag_session* session);

/* How many bytes the session holds, counted as for 'bytes_per_session'. 0 if it cannot be used any more.
   A host that keeps a session for long can make a new one when this has become too much.
   While a request is on its way, its program and its code come on top. A limit of three times what a session says after a usual shader is enough for that shader. */
size_t slag_session_bytes(const slag_session* session);

/* Provides a source, or replaces the one with the same path.
   Paths with the same identity are the same file. Without an identity, the path is taken for it.
   The content is UTF-8. Bytes that are not become replacement characters. */
slag_status slag_provide_source(slag_session* session, slag_str path, slag_str identity, slag_bytes content);

/* Says that there is no file with this path. */
slag_status slag_provide_absent(slag_session* session, slag_str path);

/* What the session has found out about modules, for a session in a later run, in another folder or on another machine.
   Checking modules takes longer than all the rest, and a session leaves out those that it knows the result of. No answer depends on that.
   The bytes contain the warnings and strings of the modules, and never become more than about a megabyte. They stay there until the next call with this session.
   The same results give the same bytes, so a host can see whether there is anything new to keep. */
slag_bytes slag_session_checks(slag_session* session);

/* Takes over what 'slag_session_checks' has given.
   'SLAG_FAILED' means that the bytes are damaged or come from another version of the library. The session goes on without them. */
slag_status slag_provide_checks(slag_session* session, slag_bytes checks);

/* Compiles a program. The status is also that of the result.
   On 'SLAG_NEED_SOURCE', provide what 'slag_result_missing' lists and call again with the same request.
   On 'SLAG_PAUSED', call again with the same request.
   If one target fails, the status is 'SLAG_FAILED', but the others still have their code.
   '*out' is never NULL afterwards. Destroy it. Its messages say what is wrong, also with the request itself. 'SLAG_LIMIT' can come without any. */
slag_status slag_compile(slag_session* session, const slag_request* request, slag_result** out);

/* Runs a compute entry point on the CPU. The program is the result of 'slag_compile' with the target 'SLAG_INTERPRETER'.
   '*out' gets the text that the program printed, messages, and what happened that a shader should avoid. */
slag_status slag_run(const slag_result* program, const slag_run_desc* desc, slag_result** out);

/* Frees a result and everything that its functions returned. */
void slag_result_destroy(slag_result* result);

slag_status slag_result_status(const slag_result* result);

/* The missing source with this position, or NULL after the last one. */
const slag_missing* slag_result_missing(const slag_result* result, size_t index);

/* The message with this position, or NULL after the last one. */
const slag_message* slag_result_message(const slag_result* result, size_t index);

/* The path of a file that was read. After the last one, 'data' is NULL.
   A host that keeps the code can compile again when one of these files changes. */
slag_str slag_result_source(const slag_result* result, size_t index);

/* The status of one target, by its position in the request. */
slag_status slag_result_target_status(const slag_result* result, uint32_t target);

/* The code that contains an entry point, by its position in the request. 'data' is NULL if there is none.
   If the request names no entry points, they have the order of the source.
   SPIR-V consists of 32-bit words with the least significant byte first, and 'data' is aligned for them. */
slag_bytes slag_result_code(const slag_result* result, uint32_t target, uint32_t entry);

/* The code for an entry point together with what it tells about its source, if the target has 'separates_debug'.
   Debuggers find it by the build identifier, which both have. 'data' is NULL if there is none. */
slag_bytes slag_result_description(const slag_result* result, uint32_t target, uint32_t entry);

/* The parameters and their bindings, or NULL if the target failed. */
const slag_reflection* slag_result_reflection(const slag_result* result, uint32_t target);

/* The same as JSON, in the form that 'slangc -reflection-json' has. */
slag_str slag_result_json(const slag_result* result, uint32_t target);

/* What a program printed when it ran. */
slag_str slag_result_text(const slag_result* result);

/* Something that happened when a program ran, or NULL after the last one. */
const slag_event* slag_result_event(const slag_result* result, size_t index);

/* Text that ends with a NUL byte. */
static inline slag_str slag_text(const char* text) {
	slag_str out;
	out.data = text;
	out.size = text ? strlen(text) : 0;
	return out;
}

#ifdef __cplusplus
}
#endif

#endif
