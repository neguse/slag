// Runs the cases of a bundle in the WebAssembly build of slag-device.

const decoder = new TextDecoder();

/** Starts a module with the bundle in it. */
async function start(module, bundle) {
	const { exports } = await WebAssembly.instantiate(module);
	const at = exports.slag_device_allocate(bundle.length);
	new Uint8Array(exports.memory.buffer, at, bundle.length).set(bundle);
	const count = exports.slag_device_open(at, bundle.length);
	const text = (at) => {
		const bytes = new Uint8Array(exports.memory.buffer, at);
		return decoder.decode(bytes.slice(0, bytes.indexOf(0)));
	};
	return {
		count,
		name: (i) => text(exports.slag_device_name(i)),
		run: (i) => text(exports.slag_device_run(i)),
		heap: () => exports.slag_device_heap(),
	};
}

/**
 * Runs all cases. `report` is called after each one with its result, and may return a promise to wait for.
 * A result has `index`, `name`, `difference` (empty when all is as on the desktop), `time` in milliseconds and `heap` in bytes.
 */
export async function run(source, bundle, report) {
	const module = source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source);
	let instance = await start(module, bundle);
	const { count } = instance;
	if (count === 0) throw new Error("the bundle has no cases, or is damaged");
	for (let index = 0; index < count; index++) {
		const name = instance.name(index);
		const begin = performance.now();
		let difference;
		let heap = 0;
		try {
			difference = instance.run(index);
			heap = instance.heap();
		} catch (error) {
			// Nothing in an instance can be used after a trap.
			difference = `slag has stopped: ${error.message}`;
			instance = await start(module, bundle);
		}
		await report({ index, count, name, difference, time: performance.now() - begin, heap });
	}
}

/** What the results say together. */
export function summary(results) {
	const sorted = (key) => results.map((r) => r[key]).sort((a, b) => a - b);
	const at = (list, part) => list[Math.min(list.length - 1, Math.floor(list.length * part))];
	const [times, heaps] = [sorted("time"), sorted("heap")];
	const different = results.filter((r) => r.difference);
	const total = times.reduce((a, b) => a + b, 0);
	const mb = (bytes) => (bytes / 1e6).toFixed(1);
	return [
		`${results.length} cases, ${different.length} different`,
		`time: ${total.toFixed(0)} ms in total, median ${at(times, 0.5).toFixed(2)}, 95% ${at(times, 0.95).toFixed(2)}, longest ${at(times, 1).toFixed(0)}`,
		`heap: median ${mb(at(heaps, 0.5))} MB, 95% ${mb(at(heaps, 0.95))}, largest ${mb(at(heaps, 1))}, with the bundle in it`,
	].join("\n");
}
