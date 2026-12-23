/* Compiles a shader file, and reads the files that slag asks for.

   cc -I include examples/compile.c libslag.a -o compile
   ./compile shader.slang metal shader.metal */
#include "slag.h"

#include <stdio.h>
#include <stdlib.h>

/* NULL if there is no such file. */
static char* read_file(const char* path, size_t* size) {
	FILE* file = fopen(path, "rb");
	char* bytes = NULL;
	long end;
	if (!file) return NULL;
	if (fseek(file, 0, SEEK_END) == 0 && (end = ftell(file)) >= 0) {
		rewind(file);
		bytes = malloc((size_t)end + 1);
		if (bytes) *size = fread(bytes, 1, (size_t)end, file);
	}
	fclose(file);
	return bytes;
}

/* Gives slag the first candidate that exists, and says that those before it do not. */
static void provide(slag_session* session, const slag_missing* missing) {
	for (size_t i = 0; i < missing->candidate_count; i++) {
		slag_str path = missing->candidates[i];
		slag_bytes content;
		/* Text from slag ends with a NUL byte. */
		char* bytes = read_file(path.data, &content.size);
		if (!bytes) {
			slag_provide_absent(session, path);
			continue;
		}
		content.data = bytes;
		slag_provide_source(session, path, slag_text(""), content);
		free(bytes);
		return;
	}
}

static slag_result* compile(slag_session* session, const slag_request* request) {
	for (;;) {
		slag_result* result;
		const slag_missing* missing;
		slag_status status = slag_compile(session, request, &result);
		if (status != SLAG_NEED_SOURCE && status != SLAG_PAUSED) return result;
		for (size_t i = 0; (missing = slag_result_missing(result, i)); i++) provide(session, missing);
		slag_result_destroy(result);
	}
}

static slag_format format_of(const char* name) {
	static const struct {
		const char* name;
		slag_format format;
	} all[] = {{"spirv", SLAG_SPIRV}, {"metal", SLAG_METAL}, {"wgsl", SLAG_WGSL}, {"hlsl", SLAG_HLSL}, {"glsl", SLAG_GLSL}, {"dxil", SLAG_DXIL}};
	for (size_t i = 0; i < sizeof all / sizeof *all; i++) {
		if (strcmp(all[i].name, name) == 0) return all[i].format;
	}
	return SLAG_CHECK_ONLY;
}

static void print_parameters(const slag_scope* scope) {
	for (size_t i = 0; i < scope->parameter_count; i++) {
		const slag_variable* p = scope->parameters[i];
		printf("%s:", p->name.data);
		for (size_t k = 0; k < p->offset_count; k++) {
			const slag_offset* o = &p->offsets[k];
			printf(" space %u set %u index %llu", o->space, o->set, (unsigned long long)o->index);
		}
		printf("\n");
	}
}

int main(int argc, char** argv) {
	slag_session* session;
	slag_result* result;
	const slag_message* message;
	slag_str file;
	slag_module_desc module = {sizeof module};
	slag_target_desc target = {sizeof target};
	slag_request request = {sizeof request};
	slag_status status;
	if (argc != 4 || !(target.format = format_of(argv[2]))) {
		fprintf(stderr, "usage: compile <file> <spirv|metal|wgsl|hlsl|glsl|dxil> <output>\n");
		return 2;
	}
	if (slag_session_create(NULL, &session) != SLAG_OK) return 1;

	file = slag_text(argv[1]);
	module.files = &file;
	module.file_count = 1;
	request.modules = &module;
	request.module_count = 1;
	request.targets = &target;
	request.target_count = 1;
	result = compile(session, &request);
	/* The result does not need its session. */
	slag_session_destroy(session);

	for (size_t i = 0; (message = slag_result_message(result, i)); i++) fprintf(stderr, "%s\n", message->page.data);
	status = slag_result_status(result);
	if (status == SLAG_OK) {
		/* All entry points are in one code. */
		slag_bytes code = slag_result_code(result, 0, 0);
		FILE* out = fopen(argv[3], "wb");
		if (!out || fwrite(code.data, 1, code.size, out) != code.size || fclose(out) != 0) {
			fprintf(stderr, "cannot write %s\n", argv[3]);
			status = SLAG_FAILED;
		}
		print_parameters(&slag_result_reflection(result, 0)->scope);
	}
	slag_result_destroy(result);
	return status == SLAG_OK ? 0 : 1;
}
