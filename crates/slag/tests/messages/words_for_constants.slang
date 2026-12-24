[RemovedSince(-1, "use 'fresh' now")]
int stale() { return 1; }
[RemovedSince(12000, "it is gone")]
int future() { return 1; }

int fresh()
{
    return stale();
}

// What the word 'static' or 'const' alone says about a global variable.
extern static int shared;
const int from_host = 1;
static const int empty;

constexpr int seven = 7;
constexpr int doubled(int x) { return x * 2; }
