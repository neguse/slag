// Words that stand before several declarations at once and say nothing about some of them.

inline float gravity = 9.8, mass;
override struct Grid { int width; } grid;
readonly struct Cell { int height; };
dyn enum Color { Red, Green } color;
static struct Size { int length; } size;

struct Ball {
    in float radius, weight;
    volatile restrict float3 speed, place;
    override float volume, density;
    globallycoherent linear float heat, light;
}

float scale(float x, float y) {
    uniform __constref float z, w;
    z = w = x * y;
    groupshared float a, b;
    a = b = z;
    groupshared int c, d = 2;
    nointerpolation static float e, f;
    return a + b + c + d + w;
}

[sealed] [nonsense] struct Box { int depth; } box;
[sealed] int edge, corner;
[sealed] [mutating] struct Lid { int depth; } lid;
