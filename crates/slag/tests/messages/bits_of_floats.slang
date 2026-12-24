// The bits of a number, known while compiling.

static const int ONE = __floatAsInt(1.0);
static int by_exponent[(ONE >> 23) - 126];

int calculated(float x) { return __floatAsInt(x); }
int not_a_float() { return __floatAsInt(3); }
int64_t these_are_fine() { return __floatAsInt(half(-1)) + __floatAsInt(-1.0) + __floatAsInt(double(2)); }
