#include "none.h"
#if UNKNOWN > 1
#endif
#define TWICE(x) ((x) * 2)
#undef NEVER
#error this is wrong
void main() { int z = TWICE(1, 2); }
#if 1
