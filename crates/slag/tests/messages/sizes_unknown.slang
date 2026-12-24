struct Open { int n; float items[]; }
struct Outer { int k; Open last; }
struct Early { float items[]; int after; static int free; }
struct TwoOpen { float a[]; Open b; int c; }
struct Derived : Open { int more; }

cbuffer Constants
{
    int used;
    Open tail;
}
ConstantBuffer<Outer> outer;
ParameterBlock<float[]> block;
StructuredBuffer<Open> elements;
StructuredBuffer<float[]> lists[2];

static Open mine;
groupshared float shared[];
Open many[2];
float lengths[3][];

// The host or the caller has the memory of these.
uniform Open* pointer;
Texture2D textures[];
ConstantBuffer<Texture2D[]> only_textures;
Texture2D rows[][4];
float sum(float list[]) { return list[0]; }

float take(Open one, inout Outer two) { return one.n + two.k; }

void f()
{
    Open local;
    float list[];
    let copy = *pointer;
    static float kept[];
    Open pair[2];
}
