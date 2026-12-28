// Uses slag.js in the way that a page does.
//
//     node test.mjs slag.wasm

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import * as all from "./slag.js";

const { Defect, Session, load } = all;

const slag = await load(await readFile(process.argv[2]));

const files = {
	"shaders/main.slang": `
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
}
`,
	"shaders/scale.slang": "module scale; public float scaled(float x) { return x * 2; }",
};
const read = async (path) => files[path] ?? null;
const main = (...formats) => ({
	modules: [{ files: ["shaders/main.slang"] }],
	targets: formats.map((format) => ({ format })),
});

// The types of the structs are made from the declarations in Rust. Those of the classes are written by hand.
test("the types name exactly what a page can use", async () => {
	const text = await readFile(new URL("slag.d.ts", import.meta.url), "utf8");
	const names = (pattern, text) => [...text.matchAll(pattern)].map((m) => m[1]).sort();
	assert.deepEqual(names(/^export (?:const|function|class) (\w+)/gm, text), Object.keys(all).sort());
	const session = await slag.createSession();
	const made = [slag, session, session.compile(main("wgsl")), await slag.createLanguageServer()];
	const classes = [...text.matchAll(/^export class (\w+) \{\n([^]*?)^\}/gm)];
	assert.deepEqual(names(/^(.*)$/gm, classes.map((c) => c[1]).join("\n")), made.map((m) => m.constructor.name).sort());
	for (const [, name, body] of classes) {
		const one = made.find((m) => m.constructor.name === name);
		const own = [...Object.getOwnPropertyNames(all[name].prototype), ...Object.keys(one)];
		const told = names(/^\t(?:readonly )?(\w+)[(:]/gm, body);
		assert.deepEqual(told, own.filter((n) => n !== "constructor" || told.includes(n)).sort(), name);
	}
});

test("the module needs nothing from the page", () => {
	assert.deepEqual(WebAssembly.Module.imports(slag.module), []);
});

test("a page fetches what is missing and gets code", async () => {
	const session = await slag.createSession();
	const result = await session.compileWith(main("wgsl", "spirv", "metal"), read);
	assert.equal(result.status, "ok", result.messages[0]?.page);
	assert.match(result.source(0), /@compute/);
	assert.deepEqual([...result.code(1).slice(0, 4)], [3, 2, 35, 7]);
	assert.match(result.source(2), /\[\[kernel\]\]/);
	assert.equal(result.code(3), null);
	assert.deepEqual(result.sources, Object.keys(files));
	const [block, sampler, output] = result.reflection().scope.parameters;
	assert.equal(block.name, "material");
	assert.equal(block.type.kind, "parameter_block");
	assert.deepEqual(block.type.element.fields.map((f) => f.name), ["color", "map"]);
	assert.equal(block.type.element.fields[1].type.shape, "2d");
	assert.equal(output.type.stride, 4);
	assert.deepEqual(sampler.offsets, [{ space: "descriptor", set: 0, index: 0 }]);
	assert.equal(JSON.parse(result.json()).parameters.length, 3);
	result.dispose();
	assert.throws(() => result.text, /disposed/);
});

test("a page asks for each file once, and for all that a file names at the same time", async () => {
	const texts = {
		"m.slang": '#include "a.h"\n#include "b.h"\nimport c;\nimport d;\nint f() { return A + B + c() + d(); }',
		"a.h": "#define A 1",
		"b.h": "#define B 2",
		"c.slang": "import d; public int c() { return d(); }",
		"d.slang": "public int d() { return 4; }",
	};
	const rounds = [];
	const session = await slag.createSession();
	const result = await session.compileWith({ modules: [{ files: ["m.slang"] }] }, async (path) => {
		if (!rounds.at(-1)?.isOpen) rounds.push({ isOpen: true, paths: [] });
		const round = rounds.at(-1);
		round.paths.push(path);
		await new Promise((done) => setTimeout(done, 5));
		round.isOpen = false;
		return texts[path];
	});
	assert.equal(result.status, "ok", result.messages[0]?.page);
	assert.deepEqual(rounds.map((r) => r.paths), [["m.slang"], ["a.h", "b.h", "c.slang", "d.slang"]]);
});

test("without a way to read files, the result says what is missing", async () => {
	const session = await slag.createSession();
	const { status, missing } = session.compile(main("wgsl"));
	assert.equal(status, "need_source");
	assert.deepEqual(missing, [
		{ written: "shaders/main.slang", from: "", need: "main", candidates: ["shaders/main.slang"], isGuess: false },
	]);
	const result = await session.compileWith(main("wgsl"), async () => null);
	assert.equal(result.status, "failed");
	assert.equal(result.messages[0].code, "E00001");
});

test("messages have places and fixes", async () => {
	const session = await slag.createSession();
	session.provide("a.slang", "float3 f(float4 v)\n{\n    return v;\n}\n");
	const { messages } = session.compile({ modules: [{ files: ["a.slang"] }] });
	assert.equal(messages.length, 1);
	const [{ severity, place, fixes, help }] = messages;
	assert.equal(severity, "error");
	assert.deepEqual(place, { path: "a.slang", line: 3, column: 12, endLine: 3, endColumn: 13 });
	assert.equal(fixes[0].replacement, ".xyz");
	assert.equal(help[0], "'.xyz' takes the first 3 components");
});

test("a compute shader runs without a GPU", async () => {
	const session = await slag.createSession();
	const program = await session.compileWith(main("interpreter"), read);
	const output = new Float32Array(4);
	const counter = new Uint32Array(1);
	const ran = program.run({
		inputs: [
			{ path: "material.color", data: new Float32Array([1, 2, 3, 4]) },
			{ kind: "texture", path: "material.map", data: new Uint8Array([255, 0, 0, 255]), format: "rgba8", shape: "2d" },
			{ kind: "sampler", path: "smooth", sampler: { min: "linear", mag: "linear" } },
			{ kind: "buffer", path: "output", data: output, output, counter },
		],
	});
	assert.equal(ran.status, "ok", ran.messages[0]?.page);
	assert.deepEqual([...output], [3, 5, 7, 9]);
	assert.deepEqual(ran.events, []);
	assert.equal(program.run({ maxWork: 10, groups: [100, 1, 1] }).status, "failed");
});

test("a page gives what rays can hit", async () => {
	const session = await slag.createSession();
	session.provide("rays.slang", `
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> output;
[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    RayQuery<> q;
    q.TraceRayInline(scene, 0, 1, { float3(2.25, 0.25, 0), 0, float3(0, 0, 1), 100 });
    q.Proceed();
    output[0] = q.CommittedRayT();
    output[1] = q.CommittedInstanceID();
}
`);
	const program = session.compile({ modules: [{ files: ["rays.slang"] }], targets: [{ format: "interpreter" }] });
	assert.equal(program.status, "ok", program.messages[0]?.page);
	const output = new Float32Array(2);
	const corners = new Float32Array([0, 0, 3, 0, 1, 3, 1, 0, 3]);
	const scene = {
		models: [{ geometries: [{ kind: "triangles", corners, isOpaque: true }] }],
		instances: [{ id: 6 }, { id: 7, transform: [1, 0, 0, 2, 0, 1, 0, 0, 0, 0, 1, 1] }],
	};
	const inputs = [{ kind: "scene", path: "scene", scene }, { kind: "buffer", path: "output", data: output, output }];
	const ran = program.run({ inputs });
	assert.equal(ran.status, "ok", ran.messages[0]?.page);
	assert.deepEqual([...output], [4, 7]);
});

test("an editor in a page gets answers, and learns which files are missing", async () => {
	const server = await slag.createLanguageServer();
	const ask = (method, params, id = 1) => server.send({ jsonrpc: "2.0", id, method, params }).messages.find((m) => m.id === id).result;
	const tell = (method, params) => server.send({ jsonrpc: "2.0", method, params });
	const folder = { uri: "file:///shaders", name: "shaders" };
	assert(ask("initialize", { capabilities: {}, workspaceFolders: [folder] }).capabilities.hoverProvider);
	tell("initialized", {});
	const uri = "file:///shaders/main.slang";
	const text = files["shaders/main.slang"];
	tell("textDocument/didOpen", { textDocument: { uri, languageId: "slang", version: 1, text } });
	const line = text.split("\n").findIndex((l) => l.includes("scaled("));
	const position = { line, character: text.split("\n")[line].indexOf("scaled") };
	const place = { textDocument: { uri }, position };
	assert.equal(ask("textDocument/hover", place), null);
	assert(server.isBehind);
	const { messages, missing } = server.findMistakes();
	assert.equal(messages.at(-1).params.diagnostics[0].range.start.line, 1);
	assert(missing.includes("/shaders/scale.slang"), missing.join());
	for (const path of missing) {
		const content = files[path.slice(1)];
		if (content) server.provide(path, content);
		else server.provideAbsent(path);
	}
	assert.match(ask("textDocument/hover", place).contents.value, /func scaled\(float x\) -> float/);
	assert.deepEqual(server.findMistakes().messages.at(-1).params.diagnostics, []);
	assert(!server.isBehind);
	assert.deepEqual(ask("textDocument/formatting", { textDocument: { uri }, options: {} }), []);
});

test("mistakes of the page are exceptions that say what is wrong", async () => {
	const session = await slag.createSession();
	const told = (request) => {
		try {
			session.compile(request);
		} catch (e) {
			assert(e instanceof TypeError, e);
			return e.message;
		}
		assert.fail("nothing was thrown");
	};
	assert.equal(told({}), "request->modules is empty, so there is nothing to compile");
	assert.match(told(main("wgls")), /^request.targets\[0\].format is 'wgls', but it has to be one of 'check_only', 'spirv'/);
	assert.equal(told({ ...main("wgsl"), target: [] }), "request has no 'target'");
	assert.equal(told({ modules: "a.slang" }), "request.modules has to be an array");
	assert.equal(told({ modules: ["a.slang"] }), "request.modules[0] has to be an object, and not a.slang");
	assert.equal(told({ ...main("wgsl"), searchPaths: [1] }), "request.searchPaths[0] has to be text or bytes, and not 1");
	assert.equal(session.compile({ ...main("wgsl"), isComplete: true }).status, "failed");
});

test("a page chooses what the code is like and what is checked", async () => {
	const session = await slag.createSession();
	session.provide("a.hlsl", `
enum Color { Red, Green };
cbuffer Data { float shade; };
RWStructuredBuffer<float> output;
[shader("compute")] [numthreads(1, 1, 1)] void main() { shade += int(Green); output[0] = Data.shade; }
`);
	const modules = [{ files: ["a.hlsl"] }];
	const target = { format: "hlsl", keepsNames: true };
	assert.equal(session.compile({ modules, targets: [target] }).status, "failed");
	const dialect = { allowsAssignedParameters: true, hasUnscopedEnums: true, hasNamedBlocks: true, denormals32: "flush" };
	const result = session.compile({ modules, targets: [target, { format: "spirv", separatesDebug: true, lines: "full" }], ...dialect });
	assert.equal(result.status, "ok", result.messages[0]?.page);
	assert.match(result.source(0), /cbuffer Data /);
	assert(result.description(1).length > result.code(1).length);
	assert.equal(result.description(0), null);
	const [text] = [session.compile({ modules, targets: [{ format: "preprocessed" }] }).source()];
	assert.match(text, /^enum Color \{ Red , Green \} ;/);
});

test("work in small steps gives the same code", async () => {
	const session = await slag.createSession();
	const atOnce = await session.compileWith(main("wgsl"), read);
	const other = await slag.createSession();
	const inSteps = await other.compileWith({ ...main("wgsl"), workPerCall: 1000 }, read);
	assert.equal(inSteps.source(), atOnce.source());
});

test("a page can say how much memory a session may take", async () => {
	const session = await slag.createSession();
	const compile = (bytesPerSession) => session.compileWith({ ...main("wgsl"), bytesPerSession }, read);
	assert.equal((await compile(100_000)).status, "limit");
	assert(session.bytes < 100_000);
	assert.equal((await compile(100_000_000)).status, "ok");
	assert(session.bytes > 100_000);
});

test("a page keeps what is known about modules for the next visit", async () => {
	const visit = async (given) => {
		const session = await slag.createSession();
		const isTaken = session.provideChecks(given);
		const result = await session.compileWith(main("wgsl"), read);
		return { isTaken, code: result.source(), checks: session.checks() };
	};
	const first = await visit(new Uint8Array());
	assert.equal(first.isTaken, false);
	assert.deepEqual(await visit(first.checks), { ...first, isTaken: true });
});

test("after a defect only that session is lost", async () => {
	const { exports } = await WebAssembly.instantiate(slag.module, {});
	const broken = () => {
		throw new WebAssembly.RuntimeError("unreachable");
	};
	const session = new Session({ exports: { ...exports, slag_compile: broken } });
	assert.throws(() => session.compile(main("wgsl")), Defect);
	assert.throws(() => session.provide("a", "b"), Defect);
	const other = await slag.createSession();
	assert.equal((await other.compileWith(main("wgsl"), read)).status, "ok");
});
