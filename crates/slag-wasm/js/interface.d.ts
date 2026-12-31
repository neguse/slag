// This file is made from the source of slag. Do not change it by hand.

/**
 * What became of a call.
 * - `failed`: The program has mistakes. The messages describe them.
 * - `need_source`: Provide what `missing` lists, and call again.
 * - `paused`: The work allowed for one call is done. Call again with the same request to go on.
 * - `limit`: The work allowed for the request is done, or the session would hold more bytes than it may.
 * - `invalid_argument`: The host made a mistake. The message of the result says which one.
 * - `internal_error`: slag has a defect. The message of the result describes it. The session cannot be used any more.
 */
export type Status =
	| "ok"
	| "failed"
	| "need_source"
	| "paused"
	| "limit"
	| "invalid_argument"
	| "internal_error";

/** - `from_name`: The file name decides: `.hlsl`, the names of GLSL, or else Slang. */
export type Language =
	| "from_name"
	| "slang"
	| "hlsl"
	| "glsl";

/**
 * What to make of a program.
 * - `check_only`: Only messages.
 * - `interpreter`: A program for `run`. It has no code.
 * - `dxil`: A container for Direct3D 12, with the digest that it checks. It has one entry point. Several entry points together make a library.
 * - `preprocessed`: The tokens of the files after preprocessing, as text. Nothing else is made of the program then. The code with number 0 is that of the first file, and so on, without regard to entry points.
 */
export type Format =
	| "check_only"
	| "spirv"
	| "metal"
	| "wgsl"
	| "hlsl"
	| "glsl"
	| "interpreter"
	| "dxil"
	| "preprocessed";

/**
 * - `none`: The attribute of the function decides.
 * - `node`: A node of a work graph.
 */
export type Stage =
	| "none"
	| "vertex"
	| "hull"
	| "domain"
	| "geometry"
	| "fragment"
	| "compute"
	| "ray_generation"
	| "intersection"
	| "any_hit"
	| "closest_hit"
	| "miss"
	| "callable"
	| "mesh"
	| "amplification"
	| "node";

/** - `row_major`: Rows lie one after the other. */
export type MatrixOrder =
	| "row_major"
	| "column_major";

/**
 * How neighbouring fields of some bits, such as `uint a : 3;`, share an integer.
 * - `dense`: The first field has the lowest bits, and fields with types of different sizes may share.
 * - `msvc`: The first field has the lowest bits, and a type of another size starts a new integer.
 * - `msvc_from_top`: As `msvc`, but the first field has the highest bits.
 */
export type BitPacking =
	| "dense"
	| "msvc"
	| "msvc_from_top";

/**
 * How data lies in a buffer.
 * - `default`: Those that are usual for the target.
 * - `scalar`: Every number is aligned to its own size.
 * - `d3d_structured_buffer`: As `scalar`, but the size of a struct is a multiple of its alignment.
 */
export type Rules =
	| "default"
	| "std140"
	| "std430"
	| "scalar"
	| "d3d_constant_buffer"
	| "d3d_structured_buffer"
	| "metal"
	| "wgsl"
	| "c";

/**
 * How much the code tells about its source.
 * - `full`: Also the texts of the files, functions and variables, where the language has a form for them.
 */
export type Lines =
	| "none"
	| "files_and_lines"
	| "full";

/**
 * How `#line` names a file.
 * - `usual`: As every compiler of the language takes it.
 * - `names`: By its name. A compiler of GLSL needs an extension for that.
 * - `numbers`: By a number, as in GLSL. Compilers of the other languages do not take it.
 */
export type LineFiles =
	| "usual"
	| "names"
	| "numbers";

/**
 * What happens to numbers closer to zero than the smallest one with all of its digits.
 * - `any`: What the device likes best.
 * - `flush`: Arithmetic takes them for zero and gives zero in their place.
 */
export type Denormals =
	| "any"
	| "preserve"
	| "flush";

/**
 * - `main`: The request names the file.
 * - `part`: `__include`, a further file of the same module.
 */
export type Need =
	| "main"
	| "include"
	| "import"
	| "part";

export type Severity =
	| "note"
	| "warning"
	| "error";

/**
 * What bindings and sizes count.
 * - `bytes`: Bytes of a buffer.
 * - `descriptor`: Vulkan and WebGPU: bindings of a descriptor set or bind group.
 * - `b_register`: Direct3D: registers `b`, `t`, `u` and `s`. The set is the register space. With `shifts` they also occur on Vulkan and WebGPU, where each one is the descriptor with the same set and number.
 * - `metal_argument`: Members of a Metal argument buffer.
 * - `set`: Whole descriptor sets, bind groups or register spaces.
 * - `first_set`: How many sets to add to those of everything inside.
 * - `input`: Locations of what comes from the stage before.
 * - `interface_type`: Values of interfaces whose type a request can fix, in the order of `arguments`.
 */
export type Space =
	| "bytes"
	| "descriptor"
	| "b_register"
	| "t_register"
	| "u_register"
	| "s_register"
	| "metal_buffer"
	| "metal_texture"
	| "metal_sampler"
	| "metal_argument"
	| "push_constant"
	| "shader_record"
	| "input_attachment"
	| "set"
	| "first_set"
	| "input"
	| "output"
	| "specialization_constant"
	| "ray_payload"
	| "hit_attribute"
	| "callable_payload"
	| "interface_type"
	| "interface_value";

/**
 * - `none`: Something that has no layout, such as the result of a function without one.
 * - `parameter_block`: A constant buffer together with the resources of its struct.
 * - `raw_buffer`: `ByteAddressBuffer` and its relatives.
 * - `texture`: Also typed buffers, whose shape is `buffer`.
 * - `texture_and_sampler`: A texture and its sampler in one parameter.
 * - `stream`: The vertices that a geometry shader writes.
 * - `other`: Something else. `name` says what.
 * - `interface`: A value of an interface. `choices` says which types it can have.
 */
export type TypeKind =
	| "none"
	| "scalar"
	| "vector"
	| "matrix"
	| "array"
	| "struct"
	| "constant_buffer"
	| "parameter_block"
	| "structured_buffer"
	| "raw_buffer"
	| "texture"
	| "sampler"
	| "texture_and_sampler"
	| "acceleration_structure"
	| "pointer"
	| "stream"
	| "other"
	| "interface";

export type Scalar =
	| "scalar_none"
	| "bool"
	| "int8"
	| "int16"
	| "int32"
	| "int64"
	| "uint8"
	| "uint16"
	| "uint32"
	| "uint64"
	| "float16"
	| "float32"
	| "float64";

/**
 * - `buffer`: A row of texels without mip levels.
 * - `subpass`: What an earlier subpass has written for the pixel.
 */
export type Shape =
	| "none"
	| "1d"
	| "2d"
	| "3d"
	| "cube"
	| "buffer"
	| "subpass";

/**
 * - `min_mip`: A texture that notes the most detailed level that each region of another one needed.
 * - `mip_region`: A texture that notes which regions of which levels of another one were used.
 */
export type Access =
	| "read"
	| "read_write"
	| "write"
	| "ordered"
	| "append"
	| "consume"
	| "min_mip"
	| "mip_region";

export type ArgumentKind =
	| "other"
	| "integer"
	| "number"
	| "text";

/**
 * What the host gives to a program that runs in the interpreter.
 * - `data`: Bytes that go to a place, such as a field of a constant buffer, or the value of a specialization constant.
 * - `buffer`: A buffer. If the parameter is a pointer, it points to the buffer.
 * - `type`: The type of a value of an interface. Later paths then lead to what is in a value of that type.
 * - `scene`: What rays can hit, for an acceleration structure.
 */
export type InputKind =
	| "data"
	| "buffer"
	| "texture"
	| "sampler"
	| "type"
	| "scene";

/**
 * - `triangles`: Three corners for each.
 * - `boxes`: The smallest and the largest corner of each. The shader finds out what is inside.
 */
export type GeometryKind =
	| "triangles"
	| "boxes";

/**
 * What an instance says about hits that count without asking the shader.
 * - `of_model`: The geometries of the model decide.
 */
export type Opacity =
	| "of_model"
	| "opaque"
	| "not_opaque";

export type Filter =
	| "nearest"
	| "linear";

/** What a coordinate outside of 0 to 1 means. */
export type Address =
	| "wrap"
	| "mirror"
	| "clamp"
	| "border"
	| "mirror_once";

export type Compare =
	| "never"
	| "less"
	| "equal"
	| "less_equal"
	| "greater"
	| "not_equal"
	| "greater_equal"
	| "always";

/**
 * Something that a shader should not do. The interpreter goes on with a fixed result, but a GPU may do something else.
 * - `missing_resource`: Nothing is bound to a resource that is used.
 * - `undefined`: The language does not say what happens. Something was read before it was written, a floating-point number became an integer that cannot hold it, the lower limit of a `clamp` is above the upper one, or a place in a raw buffer is no multiple of the size of what is there.
 * - `split_barrier`: Only some threads of a group reached a barrier.
 */
export type EventKind =
	| "read_outside"
	| "write_outside"
	| "missing_resource"
	| "undefined"
	| "division_by_zero"
	| "split_barrier"
	| "unreachable";

export interface Define {
	name?: string;
	value?: string;
}

export interface SessionDesc {
}

/** One translation unit. Its files make up one module. */
export interface ModuleDesc {
	/** Empty to use the name that the source gives, or that of the first file. */
	name?: string;
	files?: string[];
	language?: Language;
	/**
	 * The types of the values of interfaces in the parameters outside of functions, in the order of the source.
	 * `__Dynamic` stands for one that is only known when the program runs. Without any, all are like that.
	 */
	arguments?: string[];
}

export interface EntryDesc {
	/** The position of the module in the request. */
	module?: number;
	stage?: Stage;
	/** The name of the function, with its generic arguments if it has any, such as `shade<Metal>`. */
	name?: string;
	/** The generic arguments if the name has none, then the types of the values of interfaces in the parameters. */
	arguments?: string[];
}

/** A type that the host puts into values of an interface. The program may never do that itself, and then it does not know the type. */
export interface ConformanceDesc {
	/** The position of the module in the request, from which the names are seen. */
	module?: number;
	type?: string;
	interfaceName?: string;
	/** To choose what the header of a value has for the type. Otherwise the types of an interface get the numbers from 0 on that are left. */
	hasNumber?: boolean;
	number?: number;
}

/**
 * Adds a number to the bindings that come from one kind of Direct3D register. A negative one makes them smaller.
 * In Metal, buffers move with `b`, textures with `t` and samplers with `s`.
 */
export interface Shift {
	/** One of the four kinds of registers. */
	space?: Space;
	/** The descriptor set, or `ALL_SETS`. */
	set?: number;
	by?: number;
}

export interface TargetDesc {
	format?: Format;
	/**
	 * The newest version that the code may need, such as 1 and 3 for SPIR-V 1.3. For HLSL and DXIL it is the shader model.
	 * What this version does not have is a mistake to use, unless `capabilities` names it.
	 * Without a version, nothing is refused for this reason. SPIR-V, GLSL and DXIL then name the oldest version that is enough.
	 */
	versionMajor?: number;
	versionMinor?: number;
	/** How constant buffers lie in memory, unless their type says it. */
	constantRules?: Rules;
	/** The same for other buffers. */
	storageRules?: Rules;
	/** To get a code for each entry point instead of one for all. */
	separate?: boolean;
	lines?: Lines;
	/** If only the reflection is wanted. */
	onlyReflection?: boolean;
	/** How the entry point is called in the code. Empty to keep its name where the language allows it. */
	entryName?: string;
	shifts?: Shift[];
	/** To bind the buffer with the loose parameters at `globalsSet` and `globalsBinding`. Metal has no sets, so only the binding counts there. */
	hasGlobalsBinding?: boolean;
	globalsSet?: number;
	globalsBinding?: number;
	/** To look for a free descriptor set for bindless resources from `bindlessSet` on. */
	hasBindlessSet?: boolean;
	bindlessSet?: number;
	/** Features of the device, such as `SPV_KHR_ray_query`. With any of them, what they lack is a mistake to use. */
	capabilities?: string[];
	/** To get a library of Direct3D even for a single entry point. One code of DXIL for several of them always is one. */
	library?: boolean;
	/** The compiler that gets the code may not fuse or reorder any arithmetic, as if all variables were `precise`. */
	exactArithmetic?: boolean;
	lineFiles?: LineFiles;
	/**
	 * Parameters, and the members of constant buffers, are called as in the source where the language allows it.
	 * Otherwise every name has a number behind it, so that no name is a word of any language.
	 */
	keepsNames?: boolean;
	/** HLSL gets the members of constant buffers without a struct around them, unless something takes the whole buffer. */
	spreadsBuffers?: boolean;
	/** HLSL says where a parameter is bound only if the source does. The compiler of HLSL chooses the other places, which the reflection does not know. */
	onlyNamedRegisters?: boolean;
	/** The code also declares the parameters that nothing uses. DXIL has no place for them. */
	keepsParameters?: boolean;
	/**
	 * Vertices for Vulkan and OpenGL get the position with the other sign in `y`, so that a viewport of Direct3D fits.
	 * Every stage before the fragment shader does it, so set it only for the last of them.
	 */
	turnsY?: boolean;
	/** Fragment shaders for Vulkan and OpenGL read `w` of the position as in Direct3D, where it is not `1/w`. */
	invertsW?: boolean;
	/** SPIR-V names the types and the semantics that the source has for parameters, as tools for reflection want it. */
	tellsTypes?: boolean;
	/** SPIR-V with `files_and_lines` also has the texts of the files. With `full` it always has them. */
	hasSources?: boolean;
	/** SPIR-V tells about its source only in a second module, which `description` returns. */
	separatesDebug?: boolean;
	/**
	 * The code has other names than the source, except for entry points and semantics, and tells nothing about the source, whatever `lines` says.
	 * The reflection still has the names of the source.
	 */
	hidesNames?: boolean;
	/** How many bytes apart the descriptors in the heaps of SPIR-V are. 0 stands for the size of a descriptor. */
	resourceHeapStride?: number;
	samplerHeapStride?: number;
	/** The descriptors of images and buffers are as far apart as the larger ones of both are large. Then `resourceHeapStride` has to be 0. */
	hasUnifiedHeapStride?: boolean;
	/** With `interpreter`, the format in whose place the program runs. A program that the format refuses is refused with the same messages. `run` takes the cases of `__target_switch` for it, compares the threads of a group in the fours that its code forms, and lays out buffers by its rules. Push constants, `uniform` parameters of entry points, and buffers whose type names rules that the format ignores can still lie elsewhere than in its code. Direct3D forms other fours from shader model 6.6 on, and code in HLSL does not say for which one it is, so a host that compiles it for 6.6 or later has to set `versionMajor` and `versionMinor` here too. One code of DXIL for several entry points has the shader model that all of them need together, but without `library` each of them is judged here in a code of its own and can form other fours, so a host that puts several entry points into one code of DXIL has to set `library` here too. The functions of the library can give other values than the code of the format. Without it the cases and the rules are those of a CPU. */
	standsFor?: Format;
}

/** One program, and what the host wants to have of it. */
export interface Request {
	modules?: ModuleDesc[];
	/** Without any, all functions with a `[shader]` attribute are entry points. */
	entries?: EntryDesc[];
	targets?: TargetDesc[];
	/** Folders in which to look for files after the one of the file that asks. */
	searchPaths?: string[];
	defines?: Define[];
	/** The language version for sources that do not name one, such as 2026. */
	languageVersion?: number;
	/** For matrices whose type does not say it. */
	matrixOrder?: MatrixOrder;
	/** Every source has been provided. Then one that is missing is a mistake, and nothing is asked for. */
	isComplete?: boolean;
	allWarningsAreErrors?: boolean;
	/** The numbers of warnings that count as errors. */
	errors?: number[];
	/** The numbers of warnings that are left out. */
	hidden?: number[];
	/** How much work one call may do before it returns `paused`. Work is counted and not timed. */
	workPerCall?: number;
	workPerRequest?: number;
	/**
	 * How many bytes the session may hold while it works on the request, with the sources that it was given. Zero sets no limit.
	 * Text of a few lines can ask for any amount of memory, and a process that cannot get it ends.
	 */
	bytesPerSession?: number;
	conformances?: ConformanceDesc[];
	/** To get a note for each call that has to choose between several types when the program runs. */
	reportsChoices?: boolean;
	/** Whatever the code can express may be used, and what the source says about capabilities does not count. */
	ignoresCapabilities?: boolean;
	/** `&&` and `||` compute the second operand also when the first one decides the result. */
	evaluatesBothOperands?: boolean;
	bitPacking?: BitPacking;
	/** The program can import modules of the library that may still change. */
	allowsExperimentalModules?: boolean;
	/** The numbers of warnings that are shown although nobody sees them who does not ask for them. */
	shown?: number[];
	/** To get all warnings about what is often right. */
	showsPedanticWarnings?: boolean;
	/** Leaves out the warnings about variables without a value, functions that can end without one, and shifts by too much. */
	onlyEssentialChecks?: boolean;
	/** The version of a target for one language also limits the targets for others. */
	restrictsCapabilities?: boolean;
	/**
	 * What happens to denormal numbers of each size. The interpreter follows it, SPIR-V says it, and DXIL says it for 32 bits.
	 * Languages with a text have no words for it, so there the compiler that gets the code has to be told.
	 */
	denormals16?: Denormals;
	denormals32?: Denormals;
	denormals64?: Denormals;
	/** To get a note for each function with a reverse derivative about what it keeps in memory until the way back. */
	reportsKeptValues?: boolean;
	/** Warns where a value that can differ between threads is given to something that is `dynamic_uniform`. */
	checksUniformity?: boolean;
	/** A shader can assign to what the host sets, if the source is HLSL. Each run changes a copy of its own. */
	allowsAssignedParameters?: boolean;
	/** An `enum` without `class` puts its cases into the scope around it. */
	hasUnscopedEnums?: boolean;
	/** Methods of HLSL that do not say what they do with `this` may change it. */
	hasMutatingMethods?: boolean;
	/** `<string name = "x";>` after the name of a variable has no meaning, as in older sources for effects. */
	skipsAnnotations?: boolean;
	/** Every interface and type can be used with `dyn`, whatever the version of the language says. */
	allowsAnyDyn?: boolean;
	/**
	 * Images for which the source names no format have none, so SPIR-V and GLSL need a device that can use such images.
	 * Otherwise they get the only one that fits their texels, and GLSL also gets the usual one for texels of 32-bit floating-point numbers.
	 */
	leavesFormatsOpen?: boolean;
	/** A block such as a `cbuffer` that names no variable is a variable with its own name. Its members are still visible beside it. */
	hasNamedBlocks?: boolean;
	/**
	 * A variable without an initial value starts with zeros, or with what its type says about its fields.
	 * This holds for the variables of functions, for `static` ones and for the fields that a constructor leaves out.
	 */
	zeroesVariables?: boolean;
}

/**
 * A source that the host has to look for.
 * Provide the first candidate that exists, and say of those before it that they are absent.
 * If none exists, say so of all.
 */
export interface Missing {
	/** The name as the source has it. */
	written: string;
	/** The file that asks for it. Empty if the request does. */
	from: string;
	need: Need;
	candidates: string[];
	/**
	 * Another missing file comes before the line with this name, and what is in that one can make the line go away.
	 * If you have to wait for files, get this one ahead. Otherwise you can leave it out until it is asked for without this mark.
	 */
	isGuess: boolean;
}

/**
 * A part of a file. Lines and columns start at 1, and columns count bytes. The end is after the last character.
 * Without a file, the path is empty and all numbers are 0.
 */
export interface Place {
	path: string;
	line: number;
	column: number;
	endLine: number;
	endColumn: number;
}

export interface Label {
	place: Place;
	text: string;
}

/**
 * Replacing the text at the place removes the problem.
 * The path and the lines are those of the file itself, whatever '#line' calls them.
 */
export interface Fix {
	place: Place;
	replacement: string;
}

export interface Message {
	severity: Severity;
	/** Such as `E30019`. */
	code: string;
	text: string;
	/** The word or sign to which an editor goes. */
	place: Place;
	/** First what has to change, then what it conflicts with. */
	labels: Label[];
	notes: Label[];
	/** How to solve the problem. */
	help: string[];
	fixes: Fix[];
	/** The positions of the targets for which it holds. None if it holds for all. */
	targets: number[];
	/** Everything as text for people, with lines of the source. Its columns count characters, as those of an editor do. */
	page: string;
	/** Everything as lines for programs, with fields that tabs separate. Its columns count characters, too. */
	rows: string;
}

/** How much of a space something takes up. The size is `Infinity` if only the host knows it. */
export interface Use {
	space: Space;
	count: number;
}

/** A place in a space, counted from the start of what contains it. */
export interface Offset {
	space: Space;
	set: number;
	index: number;
}

/** An argument of an attribute. */
export interface Argument {
	kind: ArgumentKind;
	integer: number;
	number: number;
	text: string;
}

/** An attribute that the source declares. */
export interface Attribute {
	name: string;
	arguments: Argument[];
}

/** A type, with where its parts are. */
export interface Type {
	kind: TypeKind;
	/** The name of a struct. Empty for others. */
	name: string;
	/** For numbers, vectors and matrices. A number has 1 row and 1 column. */
	scalar: Scalar;
	rows: number;
	columns: number;
	matrixOrder: MatrixOrder;
	/** What arrays, buffers, textures, pointers and streams consist of or lead to. */
	element: Type | null;
	/** How many elements an array has, or `Infinity`. */
	count: number;
	/** The distance in bytes between elements, or between the parts of a vector or matrix. */
	stride: number;
	fields: Variable[];
	shape: Shape;
	isArray: boolean;
	isMultisampled: boolean;
	/** Used with a sampler that compares, or itself such a sampler. */
	isCompared: boolean;
	access: Access;
	uses: Use[];
	/** In bytes. */
	alignment: number;
	/** For constant buffers and parameter blocks, where the buffer itself is bound. */
	buffer: Variable | null;
	attributes: Attribute[];
	/** The types that a value of an interface can have. */
	choices: Choice[];
}

/**
 * A type that a value of an interface can have.
 * Such a value starts with a header of 16 bytes, which has the number as 32 bits at byte 8. What is inside comes after it.
 */
export interface Choice {
	/** With the names of what is around it, such as `shapes::Circle`. */
	name: string;
	number: number;
	/** How it lies there. `null` if no buffer has a value of the interface. */
	type: Type | null;
}

/** A parameter, a field, or the result of an entry point. */
export interface Variable {
	/** Empty if it has none. What a struct inherits is a field called `$base`. */
	name: string;
	type: Type | null;
	/** For a parameter, these are its bindings. */
	offsets: Offset[];
	/** By which stages and the hardware know it. */
	semantic: string;
	semanticIndex: number;
	/** How texels are stored, such as `rgba8`. */
	format: string;
	attributes: Attribute[];
}

/** Parameters that belong together. */
export interface Scope {
	parameters: Variable[];
	/** The buffer with those that are plain data. `null` if there are none. */
	buffer: Variable | null;
}

/** A binding that the code of an entry point uses. */
export interface Used {
	space: Space;
	set: number;
	index: number;
	count: number;
}

export interface Entry {
	name: string;
	stage: Stage;
	/**
	 * Threads in a group, for stages that have groups.
	 * 0 for a direction in which a specialization constant decides.
	 */
	threads: [number, number, number];
	/** The parameters that the host sets. */
	scope: Scope;
	/** All parameters in the order of the source, also those that come from the stage before. */
	parameters: Variable[];
	/** `null` if it returns nothing. */
	result: Variable | null;
	used: Used[];
	/** It runs once for each sample, and not once for each pixel. */
	runsPerSample: boolean;
	attributes: Attribute[];
}

/** A text of which the program may know only a number. */
export interface Hashed {
	text: string;
	hash: number;
}

/** The parameters of a program and where they are bound. */
export interface Reflection {
	/** The parameters that all entry points share. */
	scope: Scope;
	entries: Entry[];
	/** All texts in the code of the program, with what `getStringHash` gives for them. */
	texts: Hashed[];
	/** The descriptor set for bindless resources, or `ALL_SETS` if there is none. */
	bindlessSet: number;
}

export interface SamplerDesc {
	min?: Filter;
	mag?: Filter;
	mip?: Filter;
	/** For the three coordinates. */
	address?: [Address, Address, Address];
	border?: [number, number, number, number];
	compare?: Compare;
	lodBias?: number;
	minLod?: number;
	/** 0 for no limit. */
	maxLod?: number;
	maxAnisotropy?: number;
}

/** Triangles or boxes with the same properties. */
export interface GeometryDesc {
	kind?: GeometryKind;
	/** The corners one after the other, each with three floats. */
	corners?: string | ArrayBuffer | ArrayBufferView;
	/** A hit of a triangle counts without asking the shader. */
	isOpaque?: boolean;
}

/** What instances can show, any number of times. */
export interface ModelDesc {
	geometries?: GeometryDesc[];
}

export interface InstanceDesc {
	/** Its position in the models of the scene. */
	model?: number;
	/** What `InstanceID` gives. `InstanceIndex` gives the position of the instance. */
	id?: number;
	/** From the space of the model to the world: three rows, whose fourth number is added. All zeros mean that nothing moves. */
	transform?: [number, number, number, number, number, number, number, number, number, number, number, number];
	/** A ray only meets instances that have one of the bits of its own mask. 0 counts as 0xff. */
	mask?: number;
	/** What it adds to the number of the record with the shaders of a hit. */
	recordOffset?: number;
	opacity?: Opacity;
	/** Rays that leave out one side of the triangles do not do so here. */
	isTwoSided?: boolean;
	/** The front of a triangle is where its corners go against the clock, and not with it. */
	isFlipped?: boolean;
}

/** The content of an acceleration structure. */
export interface SceneDesc {
	models?: ModelDesc[];
	instances?: InstanceDesc[];
}

/** Something for a parameter, or for a part of one. */
export interface Input {
	kind?: InputKind;
	/** As in the source, such as `params.lights[2]`. `#n` is the parameter or field with position n, counted from 0. */
	path?: string;
	/** What is there before the run. Texels come level by level, then layer by layer, slice by slice and row by row. */
	data?: string | ArrayBuffer | ArrayBufferView;
	/** Where to copy what is there after the run, as much as there is room for. It may be the memory of `data`. */
	output?: ArrayBufferView;
	/** The hidden counter of a structured buffer, before and after the run. `null` if it does not matter. */
	counter?: ArrayBufferView;
	/** How texels are stored, such as `rgba8`. Not needed for a typed buffer. */
	format?: string;
	shape?: Shape;
	/** Of the largest level of a texture. 0 counts as 1, here and in the next three. */
	width?: number;
	height?: number;
	depth?: number;
	/** A cube has six for each of its elements. */
	layers?: number;
	levels?: number;
	samples?: number;
	/** Red, green and blue are stored in the curve of sRGB. */
	isSrgb?: boolean;
	/** `null` for a sampler with the values that zeros mean. */
	sampler?: SamplerDesc | null;
	/** For `type`, a name as in `choice`. */
	typeName?: string;
	/** For `scene`. */
	scene?: SceneDesc | null;
}

export interface RunDesc {
	/** The positions of the target and the entry point in the request. */
	target?: number;
	entry?: number;
	/** How many groups run along each axis. 0 counts as 1. */
	groups?: [number, number, number];
	inputs?: Input[];
	/** After how much work to stop with `limit`. */
	maxWork?: number;
	/** How many bytes the values and variables of the threads may take, or 0 for 1 GiB. The run fails when it needs more. */
	maxMemory?: number;
	/** How many bytes `printf` may write, or 0 for 16 MiB. The run fails when it writes more. */
	maxText?: number;
	/** Threads in a wave, or 0 for 32. */
	waveSize?: number;
	/** To run the last thread first. A correct shader gives the same results. */
	isReversed?: boolean;
	/** To run each wave alone until it reaches a barrier. */
	isByWave?: boolean;
}

export interface Event {
	kind: EventKind;
	/** How often it happened. */
	count: number;
	/** Where it happened first. */
	place: Place;
}

