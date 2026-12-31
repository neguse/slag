// A name in a macro that others use again and again is one mistake for each call that somebody has written.
#define ONE missing
#define TWO ONE + ONE
#define FOUR TWO + TWO
#define MANY(x) FOUR + FOUR * x + absent

int first() { return FOUR; }
int second() { return FOUR + FOUR; }
int third() { return MANY(unknown) + MANY(2); }
