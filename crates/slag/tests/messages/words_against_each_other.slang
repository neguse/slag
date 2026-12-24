// Words of which one makes the other wrong or needless.

static static const float a = 1;
row_major column_major float4x4 b;
public private float c;
in out nointerpolation linear float d;

groupshared static uint e;

struct Counter {
    int value;
    [mutating] [mutating] void add() { value += 1; }
    [mutating] [nonmutating] void take() { }
    [nonmutating] int read() const { return value; }
    static int zero() const { return 0; }
}

int free() const { return 0; }

void move(const out int x, inout out int y, const inout int z) { x = 0; y = 0; z = 0; }

[numthreads(1, 1, 1)]
[numthreads(2, 1, 1)]
void run() { }

[UnscopedEnum]
enum class Color { Red }
