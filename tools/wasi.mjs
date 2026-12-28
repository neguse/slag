// Runs a test in Node.js. `wasi.toml` tells cargo to call this.

import { readFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { WASI } from "node:wasi";

const [program, ...rest] = process.argv.slice(2);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
// Programs for WASI have no current folder, so a path without one starts at `/`.
const preopens = { "/": process.cwd(), [root]: root };
// What cargo makes can lie outside of the repository. The examples in the documentation lie elsewhere, and look at no files.
const end = program.indexOf(`${path.sep}wasm32-wasip1${path.sep}`);
if (end > 0) preopens[program.slice(0, end)] = program.slice(0, end);
const wasi = new WASI({ version: "preview1", args: [program, ...rest], env: process.env, preopens });
const { instance } = await WebAssembly.instantiate(await readFile(program), wasi.getImportObject());
process.exitCode = wasi.start(instance);
