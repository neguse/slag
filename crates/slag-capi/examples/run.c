/* Runs a compute shader on the CPU, such as in a test on a machine without a GPU.

   cc -I include examples/run.c libslag.a -o run
   ./run */
#include "slag.h"

#include <stdio.h>

static const char SOURCE[] =
	"RWStructuredBuffer<float> values;\n"
	"cbuffer Settings { float scale; float offset; }\n"
	"\n"
	"[shader(\"compute\")]\n"
	"[numthreads(4, 1, 1)]\n"
	"void main(uint3 id : SV_DispatchThreadID)\n"
	"{\n"
	"    values[id.x] = values[id.x] * scale + offset;\n"
	"    printf(\"%u: %f\\n\", id.x, values[id.x]);\n"
	"}\n";

/* Prints what went wrong. */
static int check(const slag_result* result) {
	const slag_message* message;
	const slag_event* event;
	for (size_t i = 0; (message = slag_result_message(result, i)); i++) fprintf(stderr, "%s\n", message->page.data);
	for (size_t i = 0; (event = slag_result_event(result, i)); i++) {
		fprintf(stderr, "%s:%u: event %u, %llu times\n", event->place.path.data, event->place.line, event->kind, (unsigned long long)event->count);
	}
	return slag_result_status(result) == SLAG_OK;
}

int main(void) {
	float values[4] = {1, 2, 3, 4};
	const float settings[2] = {10, 0.5f};
	slag_session* session;
	slag_result* program;
	slag_result* ran = NULL;
	slag_str file = slag_text("scale.slang");
	slag_bytes content = {SOURCE, sizeof SOURCE - 1};
	slag_module_desc module = {sizeof module};
	slag_target_desc target = {sizeof target};
	slag_request request = {sizeof request};
	slag_input inputs[2] = {{sizeof inputs[0]}, {sizeof inputs[1]}};
	slag_run_desc run = {sizeof run};
	int ok;
	if (slag_session_create(NULL, &session) != SLAG_OK) return 1;

	slag_provide_source(session, file, slag_text(""), content);
	module.files = &file;
	module.file_count = 1;
	target.format = SLAG_INTERPRETER;
	request.modules = &module;
	request.module_count = 1;
	request.targets = &target;
	request.target_count = 1;
	request.is_complete = 1;
	slag_compile(session, &request, &program);
	slag_session_destroy(session);
	ok = check(program);
	if (ok) {
		inputs[0].kind = SLAG_INPUT_BUFFER;
		inputs[0].path = slag_text("values");
		inputs[0].data.data = values;
		inputs[0].data.size = sizeof values;
		inputs[0].output = values;
		inputs[0].output_size = sizeof values;
		inputs[1].path = slag_text("Settings");
		inputs[1].data.data = settings;
		inputs[1].data.size = sizeof settings;
		run.inputs = inputs;
		run.input_count = 2;
		slag_run(program, &run, &ran);
		ok = check(ran);
	}
	if (ok) {
		printf("%s", slag_result_text(ran).data);
		for (int i = 0; i < 4; i++) printf("%g\n", values[i]);
	}
	slag_result_destroy(ran);
	slag_result_destroy(program);
	return ok ? 0 : 1;
}
