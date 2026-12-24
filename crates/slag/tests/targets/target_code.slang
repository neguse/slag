// targets: hlsl glsl metal wgsl
// Code that the program itself has written in the language of the target.

Texture2D<float4> image;
Sampler2D<float4> pair;
SamplerState smooth_sampler;

// A name stands for a function with the same arguments.
float larger(float a, float b)
{
    __intrinsic_asm "max";
}

// The text says itself where the arguments go, and their types follow the call.
vector<T, 2> both<T>(T a, T b)
{
    __target_switch
    {
    case metal:
        __intrinsic_asm "vec<$T0, 2>($0, $1)";
    case wgsl:
        __intrinsic_asm "vec2<$T0>($*0)";
    default:
        __intrinsic_asm "$TR($0, $1)";
    }
}

float4 read(Texture2D<float4> t, SamplerState s, float2 at)
{
    __target_switch
    {
    case hlsl:
        __intrinsic_asm "$0.SampleLevel($1, $2, 0)";
    case glsl:
        __intrinsic_asm "textureLod($p, $2, 0)";
    case metal:
        __intrinsic_asm "$0.sample($1, $2, level(0))";
    case wgsl:
        __intrinsic_asm "textureSampleLevel($0, $1, $2, 0)";
    }
}

// A texture with its own sampler is two arguments where the language has none like it.
float4 read_pair(Sampler2D<float4> t, float2 at)
{
    __target_switch
    {
    case hlsl:
        __intrinsic_asm "$0.SampleLevel($1, $2, 0)";
    case glsl:
        __intrinsic_asm "textureLod($0, $1, 0)";
    case metal:
        __intrinsic_asm "$0.sample($1, $2, level(0))";
    case wgsl:
        __intrinsic_asm "textureSampleLevel($0, $1, $2, 0)";
    }
}

// What an argument changes is a place, and in Metal its address.
void split(float x, out float whole)
{
    __target_switch
    {
    case metal:
        __intrinsic_asm "modf($0, *$1)";
    case wgsl:
        __intrinsic_asm "$1 = floor($0)";
    default:
        __intrinsic_asm "modf($0, $1)";
    }
}

// Values behind the text are its own.
float scaled<let N : int>(float x)
{
    __intrinsic_asm "($0 * $[0])", float(N);
}

__target_intrinsic(hlsl, "rcp($0)")
__target_intrinsic(metal, "fract($0)")
float one_of(float x)
{
    return x + 1;
}

__specialized_for_target(glsl)
float special(float x)
{
    return x * 2;
}
float special(float x)
{
    return x * 3;
}

__glsl_extension(GL_EXT_control_flow_attributes)
__glsl_version(460)
__wgsl_extension(f16)
[noinline]
float with_needs(float x)
{
    __requirePrelude("// Before all code.");
    return x - 1;
}

// The text needs only the type of the first argument, so the call leaves no value behind for it. The number of the second one stays.
float second(int2 only_its_type, float x)
{
    __intrinsic_asm "($1 + $N0)";
}

// Nobody asks for the result, and the text promises to do nothing else.
[__readNone]
float unused(float x)
{
    __intrinsic_asm "unused($0)";
}

[shader("fragment")]
float4 pixel(float2 at : AT, nointerpolation int2 k : K) : SV_Target
{
    float whole;
    split(at.x * 7, whole);
    unused(whole);
    int2 n = both(k.x, 3);
    float2 f = both(at.y, larger(at.x, 0.5));
    float4 c = read(image, smooth_sampler, at) + read_pair(pair, at);
    return c * scaled<4>(whole) + float4(f, n) + one_of(at.x) * special(at.y) + with_needs(at.x)
        + second(n * n, at.y);
}
