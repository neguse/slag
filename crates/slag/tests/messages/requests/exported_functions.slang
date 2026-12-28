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

// Only a shader has these.
export uint groups() { return WorkgroupSize().x; }

static Texture2D<float4> chosen;
Texture2D<float4> image;
export float4 reads(uint2 at) { return chosen[at]; }
[shader("fragment")]
float4 shows(float4 at : SV_Position) : SV_Target
{
    chosen = image;
    return reads(uint2(at.xy));
}

// No language has a parameter that gives a resource back.
export Texture2D<float4> gives() { return image; }
export void sets(out Texture2D<float4> to) { to = image; }
export bool goes_on(inout RayQuery<RAY_FLAG_NONE> ray) { return ray.Proceed(); }
