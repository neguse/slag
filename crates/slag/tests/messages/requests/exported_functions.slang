// Code outside of the program calls these functions, and nobody has prepared anything for them.

cbuffer Start { int2 start; }

static int late = start.x * 2;
static float3 turned = normalize(float3(1, 2, 3));
static const float3 axis = normalize(float3(1, 2, 3));

export int first() { return late; }
export float turns(float3 v)
{
    turned += v;
    return turned.x;
}
// A constant has the same value whoever computes it.
export float along(float3 v) { return dot(v, axis); }
export float reads(Texture2D<float> t) { return t[int2(0)]; }
