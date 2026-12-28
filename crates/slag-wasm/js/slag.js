// Compiles Slang shaders with slag.wasm. The types are in slag.d.ts.
//
// The functions of the module are those of slag.h. They take structs in the memory of the module, which this file writes and reads.
// Where the fields are, the module itself says, so there is no list of them here.

const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** Numbers of C: what DataView calls them, and their size. */
const NUMBERS = {
	size_t: ["Uint32", 4],
	int32_t: ["Int32", 4],
	uint32_t: ["Uint32", 4],
	int64_t: ["BigInt64", 8],
	uint64_t: ["BigUint64", 8],
	float: ["Float32", 4],
	double: ["Float64", 8],
};
const UNBOUNDED = 0xffff_ffff_ffff_ffffn;

/** Instead of the number of a descriptor set. */
export const ALL_SETS = 0xffff_ffff;

/** slag has met one of its own mistakes. The session cannot be used any more, but others can. */
export class Defect extends Error {
	name = "Defect";
}

function bytesOf(value, name = "it") {
	if (typeof value === "string") return encoder.encode(value);
	if (value instanceof ArrayBuffer) return new Uint8Array(value);
	if (ArrayBuffer.isView(value)) return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
	throw new TypeError(`${name} has to be text or bytes, and not ${value}`);
}

/** A running module: calls its functions with objects of JavaScript. */
class Machine {
	#memory;
	#view;
	/** Memory to free after the call. */
	#taken = [];
	/** What to do after the call with memory that slag has written. */
	#after = [];
	#defect;

	constructor(instance) {
		this.exports = instance.exports;
		this.#memory = instance.exports.memory;
		Object.assign(this, JSON.parse(this.#textAt(this.exports.slag_wasm_interface())));
	}

	/** The memory moves when it grows, so the view is made anew. */
	get view() {
		if (this.#view?.buffer !== this.#memory.buffer) this.#view = new DataView(this.#memory.buffer);
		return this.#view;
	}
	bytes(at, size) {
		return new Uint8Array(this.#memory.buffer, at, size);
	}
	#textAt(at) {
		const all = new Uint8Array(this.#memory.buffer, at);
		return decoder.decode(all.subarray(0, all.indexOf(0)));
	}

	#take(size) {
		const at = this.exports.slag_wasm_allocate(size);
		if (at === 0) throw new RangeError("there is no memory left for slag");
		this.#taken.push([at, size]);
		return at;
	}
	#copyIn(bytes) {
		const at = this.#take(bytes.length);
		this.bytes(at, bytes.length).set(bytes);
		return at;
	}

	#sizeOf(type) {
		return NUMBERS[type]?.[1] ?? this.records[type]?.size ?? 4;
	}

	/** Writes a value. `name` says where it comes from, for messages. */
	#write(type, at, value, name) {
		if (type.endsWith("]")) {
			const [of, length] = type.slice(0, -1).split("[");
			if (value.length !== Number(length)) throw new TypeError(`${name} needs ${length} values`);
			for (let i = 0; i < value.length; i++) this.#write(of, at + i * this.#sizeOf(of), value[i], `${name}[${i}]`);
		} else if (type === "slag_str" || type === "slag_bytes") {
			const bytes = bytesOf(value, name);
			const data = this.#copyIn(bytes);
			this.view.setUint32(at, data, true);
			this.view.setUint32(at + 4, bytes.length, true);
		} else if (type in this.records) {
			if (typeof value !== "object" || value === null) throw new TypeError(`${name} has to be an object, and not ${value}`);
			this.#writeRecord(this.records[type], at, value, name);
		} else if (type[0] === "*") {
			this.view.setUint32(at, value === null ? 0 : this.#pointTo(type.slice(1), value, name), true);
		} else if (type[0] === "&") {
			// Memory that slag writes to. What is there afterwards goes back to the host.
			const bytes = bytesOf(value, name);
			const data = this.#copyIn(bytes);
			this.view.setUint32(at, data, true);
			this.#after.push(() => bytes.set(this.bytes(data, bytes.length)));
		} else {
			this.#writeNumber(type, at, value, name);
		}
	}
	#pointTo(type, value, name) {
		const at = this.#take(this.#sizeOf(type));
		this.#write(type, at, value, name);
		return at;
	}
	#pointToAll(type, values, name) {
		const size = this.#sizeOf(type);
		const at = this.#take(size * values.length);
		values.forEach((v, i) => this.#write(type, at + i * size, v, `${name}[${i}]`));
		return at;
	}
	#writeNumber(type, at, value, name) {
		if (type === "slag_bool") value = value ? 1 : 0;
		if (type in this.constants && typeof value === "string") {
			const found = this.constants[type].find(([n]) => n === value);
			if (!found) {
				const known = this.constants[type].map(([n]) => `'${n}'`).join(", ");
				throw new TypeError(`${name} is '${value}', but it has to be one of ${known}`);
			}
			value = found[1];
		}
		const [kind] = NUMBERS[type] ?? NUMBERS.uint32_t;
		if (typeof value !== "bigint" && typeof value !== "number") throw new TypeError(`${name} has to be a number, and not ${value}`);
		if (kind.startsWith("Big")) value = value === Infinity ? UNBOUNDED : BigInt(value);
		this.view[`set${kind}`](at, value, true);
	}
	#writeRecord({ size, fields }, at, object, name) {
		for (const key of Object.keys(object)) {
			if (key === "size" || !fields.some(([n]) => n === key)) throw new TypeError(`${name} has no '${key}'`);
		}
		for (let i = 0; i < fields.length; i++) {
			const [field, offset, type] = fields[i];
			const value = field === "size" ? size : object[field];
			const count = countAfter(fields, i);
			if (count) i++;
			if (value === undefined) continue;
			if (count && type[0] === "*") {
				if (!Array.isArray(value)) throw new TypeError(`${name}.${field} has to be an array`);
				if (value.length > 0) this.view.setUint32(at + offset, this.#pointToAll(type.slice(1), value, `${name}.${field}`), true);
				this.view.setUint32(at + count[1], value.length, true);
				continue;
			}
			this.#write(type, at + offset, value, `${name}.${field}`);
			if (count) this.view.setUint32(at + count[1], value.byteLength, true);
		}
	}

	/** Reads a value. `seen` has what is known already, because types can contain each other. */
	read(type, at, seen = new Map()) {
		const view = this.view;
		if (type.endsWith("]")) {
			const [of, length] = type.slice(0, -1).split("[");
			return Array.from({ length }, (_, i) => this.read(of, at + i * this.#sizeOf(of), seen));
		}
		if (type === "slag_str" || type === "slag_bytes") {
			const data = view.getUint32(at, true);
			const bytes = this.bytes(data, view.getUint32(at + 4, true));
			if (data === 0) return null;
			return type === "slag_str" ? decoder.decode(bytes) : bytes.slice();
		}
		if (type in this.records) return this.#readRecord(type, at, seen);
		if (type[0] === "*") {
			const to = view.getUint32(at, true);
			return to === 0 ? null : this.read(type.slice(1), to, seen);
		}
		const [kind] = NUMBERS[type] ?? NUMBERS.uint32_t;
		return this.#fromNumber(type, view[`get${kind}`](at, true));
	}
	#fromNumber(type, value) {
		if (type === "slag_bool") return value !== 0;
		if (type in this.constants) return this.constants[type].find(([, n]) => n === value)?.[0] ?? value;
		return value === UNBOUNDED ? Infinity : Number(value);
	}
	#readRecord(type, at, seen) {
		const key = `${type} ${at}`;
		if (seen.has(key)) return seen.get(key);
		const out = {};
		seen.set(key, out);
		const { fields } = this.records[type];
		for (let i = 0; i < fields.length; i++) {
			const [field, offset, of] = fields[i];
			const count = countAfter(fields, i);
			if (field === "size") continue;
			if (count) {
				i++;
				const from = this.view.getUint32(at + offset, true);
				const length = this.view.getUint32(at + count[1], true);
				const one = of.slice(1);
				out[field] = Array.from({ length }, (_, k) => this.read(one, from + k * this.#sizeOf(one), seen));
			} else {
				out[field] = this.read(of, at + offset, seen);
			}
		}
		return out;
	}

	/** Calls a function of slag.h. Pointers to objects of slag are numbers. */
	call(name, ...values) {
		if (this.#defect) throw this.#defect;
		const [types, result] = this.functions[name];
		try {
			const given = types.map((type, i) => {
				const v = values[i];
				if (type in this.records) return this.#pointTo(type, v, `argument ${i + 1}`);
				if (type[0] === "*" && typeof v === "object" && v !== null) return this.#pointTo(type.slice(1), v, type.slice(6));
				return type in this.constants && typeof v === "string" ? this.constants[type].find(([n]) => n === v)?.[1] ?? -1 : (v ?? 0);
			});
			// A struct that is returned goes to a place that the caller gives.
			const to = result in this.records ? this.#take(this.#sizeOf(result)) : 0;
			if (to) given.unshift(to);
			const got = this.exports[name](...given);
			for (const f of this.#after) f();
			if (to) return this.read(result, to);
			if (result[0] === "*") return got === 0 ? null : this.read(result.slice(1), got);
			return result === "void" ? undefined : this.#fromNumber(result, got >>> 0);
		} catch (e) {
			if (!(e instanceof WebAssembly.RuntimeError) && !(e instanceof RangeError)) throw e;
			this.#taken = [];
			const text = this.#textAt(this.exports.slag_wasm_defect());
			this.#defect = new Defect(text || String(e), { cause: e });
			throw this.#defect;
		} finally {
			for (const [at, size] of this.#taken) this.exports.slag_wasm_free(at, size);
			this.#taken = [];
			this.#after = [];
		}
	}
	/** Calls a function whose last argument is a place for a new object. */
	make(name, ...values) {
		const at = this.exports.slag_wasm_allocate(4);
		const status = this.call(name, ...values, at);
		const object = this.view.getUint32(at, true);
		this.exports.slag_wasm_free(at, 4);
		return [status, object];
	}
	/** Everything that a function gives for 0, 1 and so on. */
	all(name, object) {
		const out = [];
		for (let one; (one = this.call(name, object, out.length)) !== null; ) out.push(one);
		return out;
	}
}

/** The field with the number of elements or bytes of the one before it. */
function countAfter(fields, i) {
	const next = fields[i + 1];
	const isCount = /^[*&]/.test(fields[i][2]) && next && (next[0].endsWith("Count") || next[0] === "outputSize");
	return isCount ? next : null;
}

const forgotten = new FinalizationRegistry(([machine, at]) => {
	try {
		machine.call("slag_result_destroy", at);
	} catch {
		// After a defect there is nothing left to free.
	}
});

/** What came out of a call. */
export class Result {
	#machine;
	#at;
	#known = new Map();

	constructor(machine, at) {
		this.#machine = machine;
		this.#at = at;
		forgotten.register(this, [machine, at], this);
	}
	/** Reads something once, because it does not change. */
	#once(name, read) {
		if (!this.#known.has(name)) {
			if (this.#at === 0) throw new Error("this result has been disposed of");
			this.#known.set(name, read(this.#machine, this.#at));
		}
		return this.#known.get(name);
	}
	get status() {
		return this.#once("status", (m, at) => m.call("slag_result_status", at));
	}
	get missing() {
		return this.#once("missing", (m, at) => m.all("slag_result_missing", at));
	}
	get messages() {
		return this.#once("messages", (m, at) => m.all("slag_result_message", at));
	}
	get sources() {
		return this.#once("sources", (m, at) => m.all("slag_result_source", at));
	}
	get text() {
		return this.#once("text", (m, at) => m.call("slag_result_text", at));
	}
	get events() {
		return this.#once("events", (m, at) => m.all("slag_result_event", at));
	}
	statusOf(target = 0) {
		return this.#once(`status ${target}`, (m, at) => m.call("slag_result_target_status", at, target));
	}
	code(target = 0, entry = 0) {
		return this.#once(`code ${target} ${entry}`, (m, at) => m.call("slag_result_code", at, target, entry));
	}
	source(target = 0, entry = 0) {
		const code = this.code(target, entry);
		return code && decoder.decode(code);
	}
	description(target = 0, entry = 0) {
		return this.#once(`description ${target} ${entry}`, (m, at) => m.call("slag_result_description", at, target, entry));
	}
	reflection(target = 0) {
		return this.#once(`reflection ${target}`, (m, at) => m.call("slag_result_reflection", at, target));
	}
	json(target = 0) {
		return this.#once(`json ${target}`, (m, at) => m.call("slag_result_json", at, target));
	}
	run(description = {}) {
		if (this.#at === 0) throw new Error("this result has been disposed of");
		return checked(this.#machine, "slag_run", this.#at, description);
	}
	dispose() {
		if (this.#at === 0) return;
		forgotten.unregister(this);
		this.#machine.call("slag_result_destroy", this.#at);
		this.#at = 0;
	}
}

/** Mistakes of the host are exceptions here, and those of the shader are messages. */
function checked(machine, name, ...values) {
	const result = new Result(machine, machine.make(name, ...values)[1]);
	if (result.status === "invalid_argument") {
		const [{ text }] = result.messages;
		result.dispose();
		throw new TypeError(text);
	}
	return result;
}

/** Keeps sources, and what has been found out about them. */
export class Session {
	#machine;
	#at;

	constructor(instance) {
		this.#machine = new Machine(instance);
		this.#at = this.#machine.make("slag_session_create", null)[1];
	}
	get bytes() {
		return this.#machine.call("slag_session_bytes", this.#at);
	}
	provide(path, content, identity = "") {
		this.#machine.call("slag_provide_source", this.#at, path, identity, content);
	}
	provideAbsent(path) {
		this.#machine.call("slag_provide_absent", this.#at, path);
	}
	checks() {
		return this.#machine.call("slag_session_checks", this.#at);
	}
	provideChecks(checks) {
		return this.#machine.call("slag_provide_checks", this.#at, checks) === "ok";
	}
	compile(request) {
		return checked(this.#machine, "slag_compile", this.#at, request);
	}
	async compileWith(request, read) {
		for (;;) {
			const result = this.compile(request);
			if (result.status !== "need_source" && result.status !== "paused") return result;
			const { missing } = result;
			result.dispose();
			// Lets the page do something between two calls.
			if (missing.length === 0) await new Promise((done) => setTimeout(done));
			// Several files can ask for the same one.
			const asked = new Map();
			const readOnce = (path) => {
				if (!asked.has(path)) asked.set(path, read(path));
				return asked.get(path);
			};
			await Promise.all(missing.map((m) => this.#look(m.candidates, readOnce)));
		}
	}
	/** Provides the first file that exists. */
	async #look(candidates, read) {
		for (const path of candidates) {
			const content = await read(path);
			if (content !== null && content !== undefined) return this.provide(path, content);
			this.provideAbsent(path);
		}
	}
	hasFormat(format) {
		return this.#machine.call("slag_has_format", format) === 1;
	}
	get version() {
		return this.#machine.call("slag_version");
	}
}

/** The language server for an editor in the page. It speaks the Language Server Protocol, with objects instead of text. */
export class LanguageServer {
	#machine;
	#at;
	/** Whether it has not looked for mistakes since the last change. */
	isBehind = false;

	constructor(instance) {
		this.#machine = new Machine(instance);
		if (!("slag_wasm_editor_create" in this.#machine.exports)) throw new Error("this slag.wasm was built without the language server");
		this.#at = this.#machine.exports.slag_wasm_editor_create();
	}
	provide(path, content) {
		this.#machine.call("slag_wasm_editor_provide", this.#at, path, content);
	}
	provideAbsent(path) {
		this.#machine.call("slag_wasm_editor_provide_absent", this.#at, path);
	}
	send(message) {
		return this.#read(this.#machine.call("slag_wasm_editor_send", this.#at, JSON.stringify(message)));
	}
	findMistakes() {
		return this.#read(this.#machine.call("slag_wasm_editor_idle", this.#at));
	}
	#read(said) {
		const { messages, missing, isBehind } = JSON.parse(said);
		this.isBehind = isBehind;
		return { messages, missing };
	}
}

/** Loads slag.wasm from an address, a response or bytes. */
export async function load(source) {
	if (typeof source === "string" || source instanceof URL) source = await fetch(source);
	if (typeof Response !== "undefined" && source instanceof Response) {
		if (!source.ok) throw new Error(`${source.url} cannot be loaded: ${source.status} ${source.statusText}`);
		source = await source.arrayBuffer();
	}
	return new Slag(source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source));
}

/** The compiled module. It can be sent to a worker. */
export class Slag {
	constructor(module) {
		this.module = module;
	}
	/** Each session has a memory of its own, which goes away with it. */
	async createSession() {
		return new Session(await WebAssembly.instantiate(this.module, {}));
	}
	async createLanguageServer() {
		return new LanguageServer(await WebAssembly.instantiate(this.module, {}));
	}
}
