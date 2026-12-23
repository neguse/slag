// Runs the cases of a bundle in node.
//
//     node run.mjs slag_device.wasm BUNDLE

import { readFile } from "node:fs/promises";
import { run, summary } from "./device.js";

const [module, bundle] = await Promise.all(process.argv.slice(2, 4).map((path) => readFile(path)));
const results = [];
await run(module, bundle, (r) => {
	results.push(r);
	if (r.difference) console.log(`${r.index}: ${r.difference}: ${r.name}`);
});
console.log(summary(results));
process.exitCode = results.some((r) => r.difference) ? 1 : 0;
