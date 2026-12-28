// Stands in for the parts of vkd3d that `tools/upstream/vkd3d.py` leaves out.
//
// They read HLSL and effects, which no plan of `tools/d3d12-run.c` contains, and are written for newer versions of flex and bison than macOS has.
enum { NOT_IMPLEMENTED = -5 };

int fx_parse(void) { return NOT_IMPLEMENTED; }
int tx_parse(void) { return NOT_IMPLEMENTED; }
int hlsl_parse(void) { return NOT_IMPLEMENTED; }
int hlsl_compile_effect(void) { return NOT_IMPLEMENTED; }
int preproc_lexer_parse(void) { return NOT_IMPLEMENTED; }

// A device compiles shaders in HLSL that clear writable resources, before anybody asks for such a clear. No plan does.
int without_clears(void) { return 0; }
