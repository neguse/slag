// Calls of macros that do not fit.
#define TWICE(x) ((x) + (x))
#define OPEN TWICE(
#define SAME(x) x
#define PAIR(a, b) a + b

int first = SAME(OPEN 2);
int second = PAIR(1);
int third = PAIR(1, 2, 3);
int last = TWICE(3
