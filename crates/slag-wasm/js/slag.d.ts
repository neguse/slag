// Compiles Slang shaders with slag.wasm.
//
//     const slag = await load("slag.wasm");
//     const session = await slag.createSession();
//     const request = { modules: [{ files: ["main.slang"] }], targets: [{ format: "wgsl" }] };
//     const result = await session.compileWith(request, async (path) => {
//         const response = await fetch(path);
//         return response.ok ? response.text() : null;
//     });
//     for (const m of result.messages) console.log(m.page);
//     if (result.status === "ok") device.createShaderModule({ code: result.source() });

import type { Event, Format, Message, Missing, Reflection, Request, RunDesc, Status } from "./interface.js";
export type * from "./interface.js";

type Content = string | ArrayBuffer | ArrayBufferView;

/** Instead of the number of a descriptor set. */
export const ALL_SETS: number;

/** Loads slag.wasm from an address, a response or bytes. */
export function load(source: string | URL | Response | ArrayBuffer | ArrayBufferView | WebAssembly.Module): Promise<Slag>;

/** The compiled module. It can be sent to a worker, and used there with `new Slag(module)`. */
export class Slag {
	constructor(module: WebAssembly.Module);
	readonly module: WebAssembly.Module;
	/** Each session has a memory of its own, which goes away with it. */
	createSession(): Promise<Session>;
	/** Fails if the module was built without the language server. */
	createLanguageServer(): Promise<LanguageServer>;
}

/** A message of the Language Server Protocol. */
export interface LspMessage {
	jsonrpc: "2.0";
	id?: number | string | null;
	method?: string;
	params?: unknown;
	result?: unknown;
	error?: { code: number; message: string };
}

/** What the language server says after a call. */
export interface LspAnswer {
	/** The answer to a question, and what the server says on its own. */
	messages: LspMessage[];
	/** Files that it has looked for and that nobody has provided. Provide them or say that they are absent, and it finds more. */
	missing: string[];
}

/**
 * The language server for an editor in the page. It speaks the Language Server Protocol, with objects instead of text.
 * The path of `file:///shaders/main.slang` is `/shaders/main.slang`.
 */
export class LanguageServer {
	/** Provides a file that is not open in the editor, or replaces it. */
	provide(path: string, content: Content): void;
	/** Says that there is no file with this path, or not any more. */
	provideAbsent(path: string): void;
	/** Handles a message of the editor, and answers at once. */
	send(message: LspMessage): LspAnswer;
	/** Whether it has not looked for mistakes since the last change. */
	readonly isBehind: boolean;
	/** Looks for mistakes in one open file, which takes longer than an answer. Call it when nobody has typed for a moment, as long as `isBehind` holds. */
	findMistakes(): LspAnswer;
}

/** Keeps the sources that the host provides, and what has been found out about them. */
export class Session {
	/**
	 * How many bytes the session holds, counted as for `bytesPerSession`.
	 * A page that keeps a session for long can make a new one when this has become too much.
	 * While a request is on its way, its program and its code come on top. A limit of three times what a session says after a usual shader is enough for that shader.
	 */
	readonly bytes: number;
	/**
	 * Provides a source, or replaces the one with the same path.
	 * Paths with the same identity are the same file. Without an identity, the path is taken for it.
	 */
	provide(path: string, content: Content, identity?: string): void;
	/** Says that there is no file with this path. */
	provideAbsent(path: string): void;
	/**
	 * What the session has found out about modules, for a session on another visit.
	 * Checking modules takes longer than all the rest, and a session leaves out those that it knows the result of. No answer depends on that.
	 * The same results give the same bytes, and these never become more than about a megabyte.
	 */
	checks(): Uint8Array;
	/** Takes over what `checks` has given. `false` if the bytes are damaged or come from another version. Then the session goes on without them. */
	provideChecks(checks: ArrayBuffer | ArrayBufferView): boolean;
	/**
	 * Compiles a program from the sources that have been provided.
	 * If the status is `need_source`, provide what `missing` lists and call it again. If it is `paused`, call it again.
	 * Throws a `TypeError` if the request makes no sense, and a `Defect` if slag has met one of its own mistakes.
	 */
	compile(request: Request): Result;
	/** Compiles a program, and asks for missing sources. `read` gives `null` if there is no such file. */
	compileWith(request: Request, read: (path: string) => Promise<Content | null | undefined>): Promise<Result>;
	/** Whether this build knows a format. */
	hasFormat(format: Format): boolean;
	/** 1002003 for 1.2.3. */
	readonly version: number;
}

/** What came out of a call. Targets and entry points go by their position in the request. */
export class Result {
	readonly status: Status;
	readonly missing: Missing[];
	readonly messages: Message[];
	/** The paths of all files that were read. */
	readonly sources: string[];
	statusOf(target?: number): Status;
	/** The code that contains an entry point, or `null` if there is none. */
	code(target?: number, entry?: number): Uint8Array | null;
	/** The code as text. */
	source(target?: number, entry?: number): string | null;
	/** The code together with what it tells about its source, if the target has `separatesDebug`. */
	description(target?: number, entry?: number): Uint8Array | null;
	reflection(target?: number): Reflection | null;
	/** The reflection in the form that `slangc -reflection-json` has. */
	json(target?: number): string | null;
	/** Runs a compute entry point on the CPU, if the target has the format `interpreter`. */
	run(description?: RunDesc): Result;
	/** What a program printed when it ran. */
	readonly text: string;
	/** What happened when a program ran that a shader should avoid. */
	readonly events: Event[];
	/** Frees the memory now, and not when the result is forgotten. */
	dispose(): void;
}

/** slag has met one of its own mistakes. The session cannot be used any more, but others can. */
export class Defect extends Error {}
