// Words that say nothing about the declaration after them.

nointerpolation float weight(float x) { return x; }
inline float gravity = 9.8;
static struct Grid { int width; };
groupshared typedef float Mass;

static cbuffer Frame { float time; }

interface IShape {
    static const inline int sides;
    out float area();
}

struct Ball : IShape {
    uniform float radius;
    in float mass;
    override float volume;
    static const int sides = 0;
    float area() { return radius; }
}

float scale(float x, float y) {
    out float z = x * y;
    uniform float w = z;
    inline float a = 1, b = 2;
    return z + w + a + b;
}

// They are about declarations, not about types.
struct Pair<A, B> { A first; B second; }
Pair<static int, out float> pair;
typedef uniform float Speed;
functype(in float, inline float) -> float apply;

float cut(float x) { return (static float)x; }
