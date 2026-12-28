// targets: metal wgsl glsl hlsl-6.6
// The languages have functions and types with the names of these, and the code needs some of them.

struct distance { float far; }

export float saturate(float x) { return x * 2; }
export float fract(float x) { return x * 3; }
export float mix(float a, float b) { return a - b; }
export float lerp(float a, float b) { return a + b; }
export float3 all_of_them(float3 x) { return saturate(x) + frac(x) + lerp(x, x.zyx, 0.5) + mix(x.x, 2); }
export float far(distance d) { return d.far; }

// The library has a function that fits this call as well.
export float length(float x) { return x * 4; }
export float around(float x) { return length(x) * 2; }

// This is what values without a name are called.
export uint _S1(uint a, uint b)
{
    uint c = a / b;
    return c * c + a % b;
}
