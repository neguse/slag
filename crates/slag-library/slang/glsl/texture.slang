// Reading textures with the functions of GLSL. A texture brings its sampler, and the last component of a coordinate can be a reference value or a divisor.

#define SM_4_0 texture_sm_4_0_fragment
#define MOST cpp_glsl_hlsl_spirv
#define SOME glsl_hlsl_spirv

// Everything that is declared with `NEEDS` needs what it stands for at that place of the file.
#define NEEDS

#define TEXELS vector<T.Element, 4>
#define ANY_SHAPE <T : ITexelElement, Shape : __ITextureShape, let isArray : int, let sampleCount : int, let format : int>
#define TEXTURE _Texture<T, Shape, isArray, 0, sampleCount, 0, 0, 1, format>
#define LOCATION vector<float, Shape.dimensions + isArray>
#define TEXEL_LOCATION vector<int, Shape.dimensions + isArray>
#define SLOPE vector<float, Shape.dimensions>
#define OFFSET constexpr vector<int, Shape.planeDimensions>

// The functions always give four components. Those that the texture does not have are zero.
#define FOUR __cast<vector<T.Element, 4>>

// Outside of fragment shaders the largest level is meant, because there are no neighbours that show how fast a coordinate changes.
[ForceInline] bool __hasSlopes()
{
    __stage_switch
    {
    case fragment: return true;
    case compute:
    case mesh:
    case amplification:
        __target_switch
        {
        case _GL_NV_compute_shader_derivatives:
        case SPV_KHR_compute_shader_derivatives:
        case _sm_6_6: return true;
        default: return false;
        }
    default: return false;
    }
}

[ForceInline] void __needsSlopes()
{
    __stage_switch
    {
    case fragment: return;
    default:
        __target_switch
        {
        case _GL_NV_compute_shader_derivatives:
        case SPV_KHR_compute_shader_derivatives:
        case _sm_6_6: return;
        default: static_assert(false, "GLSL: textureQueryLod() may be invoked only on a stage that has implicit derivatives.");
        }
    }
}

// What textures say about themselves.

#undef NEEDS
#define NEEDS [require(SOME, texture_size)]

#define SIZE_OF(RESULT, UNSIGNED, GENERICS, TEXTURE, LEVELS, LEVEL) \
    [ForceInline] NEEDS RESULT textureSize GENERICS(TEXTURE sampler LEVELS()) { return __cast<RESULT>(__textureSize<UNSIGNED>(sampler LEVEL())); }
#define NOTHING()
#define WITH_LOD() , int lod
#define LOD() , uint(lod)
#define COMMA ,
#define TEXEL <T : ITexelElement>

#define SIZES(RESULT, UNSIGNED, NAME) \
    SIZE_OF(RESULT, UNSIGNED, TEXEL, Sampler##NAME<T>, WITH_LOD, LOD)
#define SIZES_WITH_SHADOW(RESULT, UNSIGNED, NAME) \
    SIZES(RESULT, UNSIGNED, NAME) \
    SIZE_OF(RESULT, UNSIGNED, , sampler##NAME##Shadow, WITH_LOD, LOD)

SIZES_WITH_SHADOW(int, uint, 1D)
SIZES_WITH_SHADOW(ivec2, uvec2, 2D)
SIZES(ivec3, uvec3, 3D)
SIZES_WITH_SHADOW(ivec2, uvec2, Cube)
SIZES_WITH_SHADOW(ivec2, uvec2, 1DArray)
SIZES_WITH_SHADOW(ivec3, uvec3, 2DArray)
SIZES_WITH_SHADOW(ivec3, uvec3, CubeArray)
SIZE_OF(ivec2, uvec2, TEXEL, Sampler2DRect<T>, NOTHING, NOTHING)
SIZE_OF(ivec2, uvec2, , sampler2DRectShadow, NOTHING, NOTHING)
SIZE_OF(int, uint, <T : ITexelElement COMMA let format : int>, SamplerBuffer<T COMMA format>, NOTHING, NOTHING)
SIZE_OF(ivec2, uvec2, <T : ITexelElement COMMA let sampleCount : int>, Sampler2DMS<T COMMA sampleCount>, NOTHING, NOTHING)
SIZE_OF(ivec3, uvec3, <T : ITexelElement COMMA let sampleCount : int>, Sampler2DMSArray<T COMMA sampleCount>, NOTHING, NOTHING)

#define QUERY_LOD_GENERICS T : ITexelElement, let isArray : int, let sampleCount : int, let isShadow : int, let format : int
[__op("tex_lod.0")] float __lodInRange<X, C>(X texture, C location);
[__op("tex_lod.1")] float __lod<X, C>(X texture, C location);
[require(glsl_hlsl_metal_spirv, texture_querylod)]
[ForceInline] vec2 textureQueryLod<QUERY_LOD_GENERICS>(_Texture<T, __Shape1D, isArray, 0, sampleCount, 0, isShadow, 1, format> sampler, float p)
{
    __needsSlopes();
    return vec2(__lodInRange(sampler, p), __lod(sampler, p));
}
[require(glsl_hlsl_metal_spirv, texture_querylod)]
[ForceInline] vec2 textureQueryLod<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let sampleCount : int, let isShadow : int, let format : int>(_Texture<T, Shape, isArray, 0, sampleCount, 0, isShadow, 1, format> sampler, SLOPE p)
{
    __needsSlopes();
    return vec2(__lodInRange(sampler, p), __lod(sampler, p));
}

#undef NEEDS
#define NEEDS [require(cpp_glsl_hlsl_metal_spirv, texture_querylevels)]

#define LEVELS(NAME) \
    [ForceInline] NEEDS int textureQueryLevels<T : ITexelElement>(Sampler##NAME<T> sampler) { return __textureLevels(sampler); }
#define LEVELS_WITH_SHADOW(NAME) \
    LEVELS(NAME) \
    [ForceInline] NEEDS int textureQueryLevels(sampler##NAME##Shadow sampler) { return __textureLevels(sampler); }

LEVELS_WITH_SHADOW(1D)
LEVELS_WITH_SHADOW(2D)
LEVELS(3D)
LEVELS_WITH_SHADOW(Cube)
LEVELS_WITH_SHADOW(1DArray)
LEVELS_WITH_SHADOW(2DArray)
LEVELS_WITH_SHADOW(CubeArray)

[ForceInline] [require(SOME, image_samples)] int textureSamples<T : ITexelElement, let sampleCount : int>(Sampler2DMS<T, sampleCount> sampler) { return __textureSamples(sampler); }
[ForceInline] [require(SOME, image_samples)] int textureSamples<T : ITexelElement, let sampleCount : int>(Sampler2DMSArray<T, sampleCount> sampler) { return __textureSamples(sampler); }

// Sampling. A coordinate with one component is a scalar and not a vector, so these textures have functions of their own.

[require(cpp_cuda_glsl_hlsl_spirv, SM_4_0)]
[ForceInline] TEXELS texture<T : ITexelElement>(Sampler1D<T> sampler, float p)
{
    if (__hasSlopes())
        return FOUR(sampler.Sample(p));
    else
        return FOUR(sampler.SampleLevelZero(p));
}
[require(MOST, SM_4_0)]
[ForceInline] TEXELS texture<T : ITexelElement>(Sampler1D<T> sampler, float p, float bias)
{
    if (__hasSlopes())
        return FOUR(sampler.SampleBias(p, bias));
    else
        return FOUR(sampler.SampleLevelZero(p));
}
[require(MOST, SM_4_0)]
[ForceInline] TEXELS texture ANY_SHAPE(TEXTURE sampler, LOCATION p)
{
    if (__hasSlopes())
        return FOUR(sampler.Sample(p));
    else
        return FOUR(sampler.SampleLevelZero(p));
}
[require(MOST, SM_4_0)]
[ForceInline] TEXELS texture ANY_SHAPE(TEXTURE sampler, LOCATION p, float bias)
{
    if (__hasSlopes())
        return FOUR(sampler.SampleBias(p, bias));
    else
        return FOUR(sampler.SampleLevelZero(p));
}

[ForceInline] [require(cpp_cuda_glsl_hlsl_spirv, SM_4_0)] TEXELS textureLod<T : ITexelElement>(Sampler1D<T> sampler, float p, float lod) { return FOUR(sampler.SampleLevel(p, lod)); }
[ForceInline] [require(cpp_cuda_glsl_hlsl_spirv, SM_4_0)] TEXELS textureLod ANY_SHAPE(TEXTURE sampler, LOCATION p, float lod) { return FOUR(sampler.SampleLevel(p, lod)); }

#undef NEEDS
#define NEEDS [require(MOST, SM_4_0)]

#define SAMPLE_WITH_OFFSET(NAME, PLACE, AXES) \
    [ForceInline] NEEDS TEXELS textureOffset<T : ITexelElement>(Sampler##NAME<T> sampler, PLACE p, constexpr AXES offset, float bias = 0.0) \
    { \
        if (__hasSlopes()) \
            return FOUR(sampler.SampleBias(p, bias, offset)); \
        else \
            return FOUR(sampler.SampleLevelZero(p, offset)); \
    }

SAMPLE_WITH_OFFSET(1D, float, int)
SAMPLE_WITH_OFFSET(2D, vec2, ivec2)
SAMPLE_WITH_OFFSET(3D, vec3, ivec3)
SAMPLE_WITH_OFFSET(1DArray, vec2, int)
SAMPLE_WITH_OFFSET(2DArray, vec3, ivec2)

[ForceInline] [require(MOST, texture_sm_4_0)] TEXELS textureLodOffset<T : ITexelElement>(Sampler1D<T> sampler, float p, float lod, constexpr int offset) { return FOUR(sampler.SampleLevel(p, lod, offset)); }
[ForceInline] [require(MOST, texture_sm_4_0)] TEXELS textureLodOffset ANY_SHAPE(TEXTURE sampler, LOCATION p, float lod, OFFSET offset) { return FOUR(sampler.SampleLevel(p, lod, offset)); }

#undef NEEDS
#define NEEDS [require(MOST, texture_sm_4_1)]

[ForceInline] NEEDS TEXELS textureGrad<T : ITexelElement>(Sampler1D<T> sampler, float p, float dPdx, float dPdy) { return FOUR(sampler.SampleGrad(p, dPdx, dPdy)); }
[ForceInline] NEEDS TEXELS textureGrad ANY_SHAPE(TEXTURE sampler, LOCATION p, SLOPE dPdx, SLOPE dPdy) { return FOUR(sampler.SampleGrad(p, dPdx, dPdy)); }
[ForceInline] NEEDS TEXELS textureGradOffset<T : ITexelElement>(Sampler1D<T> sampler, float p, float dPdx, float dPdy, constexpr int offset) { return FOUR(sampler.SampleGrad(p, dPdx, dPdy, offset)); }
[ForceInline] NEEDS TEXELS textureGradOffset ANY_SHAPE(TEXTURE sampler, LOCATION p, SLOPE dPdx, SLOPE dPdy, constexpr vector<int, Shape.dimensions> offset) { return FOUR(sampler.SampleGrad(p, dPdx, dPdy, offset)); }

// Single texels.

[ForceInline] NEEDS TEXELS texelFetch<T : ITexelElement>(Sampler1D<T> sampler, int p, int lod) { return FOUR(__textureLoad<T>(sampler, p, lod)); }
[ForceInline] NEEDS TEXELS texelFetch ANY_SHAPE(TEXTURE sampler, TEXEL_LOCATION p, int lod) { return FOUR(__textureLoad<T>(sampler, p, lod)); }
[ForceInline] NEEDS TEXELS texelFetch<T : ITexelElement>(Sampler2DRect<T> sampler, ivec2 p) { return FOUR(__textureLoad<T>(sampler, p, 0)); }
[ForceInline] [require(SOME, texture_sm_4_1)] TEXELS texelFetch<T : ITexelElement, let format : int>(SamplerBuffer<T, format> sampler, int p) { return FOUR(sampler[uint(p)]); }
[ForceInline] [require(SOME, texture_sm_4_1)] TEXELS texelFetch<T : ITexelElement, let isArray : int, let sampleCount : int, let format : int>(_Texture<T, __Shape2D, isArray, 1, sampleCount, 0, 0, 1, format> sampler, vector<int, 2 + isArray> p, int lod) { return FOUR(__textureLoad<T>(sampler, p, lod)); }
[ForceInline] NEEDS TEXELS texelFetchOffset<T : ITexelElement>(Sampler1D<T> sampler, int p, int lod, constexpr int offset) { return FOUR(__textureLoad<T>(sampler, p, lod, offset)); }
[ForceInline] NEEDS TEXELS texelFetchOffset ANY_SHAPE(TEXTURE sampler, TEXEL_LOCATION p, int lod, OFFSET offset) { return FOUR(__textureLoad<T>(sampler, p, lod, offset)); }
[ForceInline] NEEDS TEXELS texelFetchOffset<T : ITexelElement>(Sampler2DRect<T> sampler, ivec2 p, constexpr ivec2 offset) { return FOUR(__textureLoad<T>(sampler, p, 0, offset)); }

// Comparing. The reference value is the last component of a coordinate, or an argument of its own when all four are taken.
// `PLACE` and `REFERENCE` are the components of the coordinate and of the reference value.

#define BIASED [require(SOME, texture_shadowbias)]
#define SHADOW [require(SOME, texture_shadowlod)]
#define COMPARE(NAME, COORDINATE, PLACE, REFERENCE) \
    [ForceInline] SHADOW float texture(sampler##NAME##Shadow sampler, COORDINATE p) \
    { \
        if (__hasSlopes()) \
            return sampler.SampleCmp(p.PLACE, p.REFERENCE); \
        else \
            return sampler.SampleCmpLevelZero(p.PLACE, p.REFERENCE); \
    } \
    [ForceInline] BIASED float texture(sampler##NAME##Shadow sampler, COORDINATE p, float bias) \
    { \
        if (__hasSlopes()) \
            return sampler.SampleCmpBias(p.PLACE, p.REFERENCE, bias); \
        else \
            return sampler.SampleCmpLevelZero(p.PLACE, p.REFERENCE); \
    }

COMPARE(1D, vec3, x, z)
COMPARE(2D, vec3, xy, z)
COMPARE(Cube, vec4, xyz, w)
COMPARE(1DArray, vec3, xy, z)
COMPARE(2DArray, vec4, xyz, w)

[ForceInline] SHADOW float texture(samplerCubeArrayShadow sampler, vec4 p, float compare)
{
    if (__hasSlopes())
        return sampler.SampleCmp(p, compare);
    else
        return sampler.SampleCmpLevelZero(p, compare);
}
[ForceInline] BIASED float texture(samplerCubeArrayShadow sampler, vec4 location, float compareValue, float bias)
{
    if (__hasSlopes())
        return sampler.SampleCmpBias(location, compareValue, bias);
    else
        return sampler.SampleCmpLevelZero(location, compareValue);
}

#define COMPARE_LEVEL(LEVEL_NEEDS, NAME, COORDINATE, PLACE, REFERENCE) \
    [ForceInline] [require(SOME, LEVEL_NEEDS)] float textureLod(sampler##NAME##Shadow sampler, COORDINATE p, float lod) { return sampler.SampleCmpLevel(p.PLACE, p.REFERENCE, lod); }

COMPARE_LEVEL(texture_sm_4_1, 1D, vec3, x, z)
COMPARE_LEVEL(texture_sm_4_1, 2D, vec3, xy, z)
COMPARE_LEVEL(texture_sm_4_1, 1DArray, vec3, xy, z)
COMPARE_LEVEL(texture_shadowlod_ext, 2DArray, vec4, xyz, w)
COMPARE_LEVEL(texture_shadowlod_ext, Cube, vec4, xyz, w)
[ForceInline] [require(SOME, texture_shadowlod_ext)] float textureLod(samplerCubeArrayShadow sampler, vec4 p, float compareValue, float lod) { return sampler.SampleCmpLevel(p, compareValue, lod); }

#define COMPARE_WITH_OFFSET(LEVEL_NEEDS, NAME, COORDINATE, PLACE, REFERENCE, AXES) \
    [ForceInline] SHADOW float textureOffset(sampler##NAME##Shadow sampler, COORDINATE p, constexpr AXES offset) \
    { \
        if (__hasSlopes()) \
            return sampler.SampleCmp(p.PLACE, p.REFERENCE, offset); \
        else \
            return sampler.SampleCmpLevelZero(p.PLACE, p.REFERENCE, offset); \
    } \
    [ForceInline] BIASED float textureOffset(sampler##NAME##Shadow sampler, COORDINATE p, constexpr AXES offset, float bias) \
    { \
        if (__hasSlopes()) \
            return sampler.SampleCmpBias(p.PLACE, p.REFERENCE, bias, offset); \
        else \
            return sampler.SampleCmpLevelZero(p.PLACE, p.REFERENCE, offset); \
    } \
    [ForceInline] [require(SOME, LEVEL_NEEDS)] float textureLodOffset(sampler##NAME##Shadow sampler, COORDINATE p, float lod, constexpr AXES offset) { return sampler.SampleCmpLevel(p.PLACE, p.REFERENCE, lod, offset); }

COMPARE_WITH_OFFSET(texture_sm_4_1, 1D, vec3, x, z, int)
COMPARE_WITH_OFFSET(texture_sm_4_1, 2D, vec3, xy, z, ivec2)
COMPARE_WITH_OFFSET(texture_sm_4_1, 1DArray, vec3, xy, z, int)
COMPARE_WITH_OFFSET(texture_shadowlod_ext, 2DArray, vec4, xyz, w, ivec2)

#define SLOPED [require(glsl_spirv, texture_shadowlod)]
#define COMPARE_SLOPED(NAME, COORDINATE, PLACE, REFERENCE, SLOPES) \
    [ForceInline] SLOPED float textureGrad(sampler##NAME##Shadow sampler, COORDINATE p, SLOPES dPdx, SLOPES dPdy) { return sampler.SampleCmpGrad(p.PLACE, p.REFERENCE, dPdx, dPdy); }
#define COMPARE_SLOPED_WITH_OFFSET(NAME, COORDINATE, PLACE, REFERENCE, SLOPES, AXES) \
    COMPARE_SLOPED(NAME, COORDINATE, PLACE, REFERENCE, SLOPES) \
    [ForceInline] SLOPED float textureGradOffset(sampler##NAME##Shadow sampler, COORDINATE p, SLOPES dPdx, SLOPES dPdy, constexpr AXES offset) { return sampler.SampleCmpGrad(p.PLACE, p.REFERENCE, dPdx, dPdy, offset); }

COMPARE_SLOPED_WITH_OFFSET(1D, vec3, x, z, float, int)
COMPARE_SLOPED_WITH_OFFSET(2D, vec3, xy, z, vec2, ivec2)
COMPARE_SLOPED_WITH_OFFSET(1DArray, vec3, xy, z, float, int)
COMPARE_SLOPED_WITH_OFFSET(2DArray, vec4, xyz, w, vec2, ivec2)
COMPARE_SLOPED(Cube, vec4, xyz, w, vec3)

// Projecting. The last component divides the others.

#define PROJECTIONS(TEXTURE_NEEDS, GENERICS, RESULT, SAMPLER, COORDINATE, PLACE, LAST, SLOPES, AXES, LEVEL_TARGETS, BIAS_NEEDS, GRADIENT_NEEDS) \
    [ForceInline] [require(SOME, TEXTURE_NEEDS)] RESULT textureProj GENERICS(SAMPLER sampler, COORDINATE p) { return texture(sampler, p.PLACE / p.LAST); } \
    [ForceInline] [require(SOME, BIAS_NEEDS)] RESULT textureProj GENERICS(SAMPLER sampler, COORDINATE p, float bias) { return texture(sampler, p.PLACE / p.LAST, bias); } \
    [ForceInline] [require(LEVEL_TARGETS, TEXTURE_NEEDS)] RESULT textureProjLod GENERICS(SAMPLER sampler, COORDINATE p, float lod) { return textureLod(sampler, p.PLACE / p.LAST, lod); } \
    [ForceInline] NEEDS RESULT textureProjLodOffset GENERICS(SAMPLER sampler, COORDINATE p, float lod, constexpr AXES offset) { return textureLodOffset(sampler, p.PLACE / p.LAST, lod, offset); } \
    [ForceInline] NEEDS RESULT textureProjOffset GENERICS(SAMPLER sampler, COORDINATE p, constexpr AXES offset) { return textureOffset(sampler, p.PLACE / p.LAST, offset); } \
    [ForceInline] BIASED_NEEDS RESULT textureProjOffset GENERICS(SAMPLER sampler, COORDINATE p, constexpr AXES offset, float bias) { return textureOffset(sampler, p.PLACE / p.LAST, offset, bias); } \
    [ForceInline] GRADIENT_NEEDS RESULT textureProjGrad GENERICS(SAMPLER sampler, COORDINATE p, SLOPES dPdx, SLOPES dPdy) { return textureGrad(sampler, p.PLACE / p.LAST, dPdx, dPdy); } \
    [ForceInline] GRADIENT_NEEDS RESULT textureProjGradOffset GENERICS(SAMPLER sampler, COORDINATE p, SLOPES dPdx, SLOPES dPdy, constexpr AXES offset) { return textureGradOffset(sampler, p.PLACE / p.LAST, dPdx, dPdy, offset); }

#undef NEEDS
#define NEEDS [require(MOST, SM_4_0)]
#define BIASED_NEEDS NEEDS
#define PROJECT(NAME, COORDINATE, PLACE, LAST, SLOPES, AXES) \
    PROJECTIONS(SM_4_0, TEXEL, TEXELS, Sampler##NAME<T>, COORDINATE, PLACE, LAST, SLOPES, AXES, cpp_cuda_glsl_hlsl_spirv, SM_4_0, [require(MOST, texture_sm_4_1)])

PROJECT(1D, vec2, x, y, float, int)
PROJECT(1D, vec4, x, w, float, int)
PROJECT(2D, vec3, xy, z, vec2, ivec2)
PROJECT(2D, vec4, xy, w, vec2, ivec2)
PROJECT(3D, vec4, xyz, w, vec3, ivec3)

#undef NEEDS
#define NEEDS [require(SOME, texture_shadowlod)]
#undef BIASED_NEEDS
#define BIASED_NEEDS BIASED

PROJECTIONS(texture_shadowlod, , float, sampler1DShadow, vec4, xyz, w, float, int, SOME, texture_shadowbias, SLOPED)
PROJECTIONS(texture_shadowlod, , float, sampler2DShadow, vec4, xyz, w, vec2, ivec2, SOME, texture_shadowbias, SLOPED)

// Gathering one component of four texels.

#undef NEEDS
#define NEEDS [require(SOME, texture_gather)]
#define PLANE <T : ITexelElement, let isArray : int, let sampleCount : int, let format : int>
#define PLANE_TEXTURE _Texture<T, __Shape2D, isArray, 0, sampleCount, 0, 0, 1, format>
#define COMPARED_PLANE <let isArray : int, let sampleCount : int, let format : int>
#define COMPARED_PLANE_TEXTURE _Texture<float, __Shape2D, isArray, 0, sampleCount, 0, 1, 1, format>

[ForceInline] NEEDS TEXELS textureGather ANY_SHAPE(TEXTURE sampler, LOCATION p, int comp = 0)
{
    switch (comp)
    {
    case 1: return sampler.GatherGreen(p);
    case 2: return sampler.GatherBlue(p);
    case 3: return sampler.GatherAlpha(p);
    }
    return sampler.GatherRed(p);
}
[ForceInline] NEEDS TEXELS textureGatherOffset PLANE(PLANE_TEXTURE sampler, vector<float, 2 + isArray> p, vector<int, 2> offset, int comp = 0)
{
    switch (comp)
    {
    case 1: return sampler.GatherGreen(p, offset);
    case 2: return sampler.GatherBlue(p, offset);
    case 3: return sampler.GatherAlpha(p, offset);
    }
    return sampler.GatherRed(p, offset);
}
[ForceInline] NEEDS TEXELS textureGatherOffsets PLANE(PLANE_TEXTURE sampler, vector<float, 2 + isArray> p, constexpr vector<int, 2> offsets[4], int comp = 0)
{
    switch (comp)
    {
    case 1: return sampler.GatherGreen(p, offsets[0], offsets[1], offsets[2], offsets[3]);
    case 2: return sampler.GatherBlue(p, offsets[0], offsets[1], offsets[2], offsets[3]);
    case 3: return sampler.GatherAlpha(p, offsets[0], offsets[1], offsets[2], offsets[3]);
    }
    return sampler.GatherRed(p, offsets[0], offsets[1], offsets[2], offsets[3]);
}
[ForceInline] NEEDS vec4 textureGather<Shape : __ITextureShape, let isArray : int, let sampleCount : int, let format : int>(_Texture<float, Shape, isArray, 0, sampleCount, 0, 1, 1, format> sampler, LOCATION p, float refZ) { return sampler.GatherCmp(p, refZ); }
[ForceInline] NEEDS vec4 textureGatherOffset COMPARED_PLANE(COMPARED_PLANE_TEXTURE sampler, vector<float, 2 + isArray> p, float refZ, vector<int, 2> offset) { return sampler.GatherCmp(p, refZ, offset); }
[ForceInline] NEEDS vec4 textureGatherOffsets COMPARED_PLANE(COMPARED_PLANE_TEXTURE sampler, vector<float, 2 + isArray> p, float refZ, constexpr vector<int, 2> offsets[4]) { return sampler.GatherCmp(p, refZ, offsets[0], offsets[1], offsets[2], offsets[3]); }

// The names from before all textures shared theirs.

#undef NEEDS
#define NEEDS [require(MOST, SM_4_0)]
#define EARLIER(NAME, COORDINATE) \
    [ForceInline] NEEDS vec4 texture##NAME(sampler##NAME sampler, COORDINATE coord) { return texture(sampler, coord); } \
    [ForceInline] NEEDS vec4 texture##NAME(sampler##NAME sampler, COORDINATE coord, float bias) { return texture(sampler, coord, bias); } \
    [ForceInline] NEEDS vec4 texture##NAME##Lod(sampler##NAME sampler, COORDINATE coord, float lod) { return textureLod(sampler, coord, lod); }
#define EARLIER_PROJECTION(NAME, COORDINATE) \
    [ForceInline] [require(SOME, SM_4_0)] vec4 texture##NAME##Proj(sampler##NAME sampler, COORDINATE coord) { return textureProj(sampler, coord); } \
    [ForceInline] [require(SOME, SM_4_0)] vec4 texture##NAME##Proj(sampler##NAME sampler, COORDINATE coord, float bias) { return textureProj(sampler, coord, bias); } \
    [ForceInline] NEEDS vec4 texture##NAME##ProjLod(sampler##NAME sampler, COORDINATE coord, float lod) { return textureProjLod(sampler, coord, lod); }

EARLIER(1D, float)
EARLIER_PROJECTION(1D, vec2)
EARLIER_PROJECTION(1D, vec4)
EARLIER(2D, vec2)
EARLIER_PROJECTION(2D, vec3)
EARLIER_PROJECTION(2D, vec4)
EARLIER(3D, vec3)
EARLIER_PROJECTION(3D, vec4)
EARLIER(Cube, vec3)

#define EARLIER_SHADOW(NAME) \
    [ForceInline] SLOPED vec4 shadow##NAME(sampler##NAME##Shadow sampler, vec3 coord) { return texture(sampler, coord); } \
    [ForceInline] [require(glsl_spirv, texture_shadowbias)] vec4 shadow##NAME(sampler##NAME##Shadow sampler, vec3 coord, float bias) { return texture(sampler, coord, bias); } \
    [ForceInline] SLOPED vec4 shadow##NAME##Proj(sampler##NAME##Shadow sampler, vec4 coord) { return textureProj(sampler, coord); } \
    [ForceInline] [require(glsl_spirv, texture_shadowbias)] vec4 shadow##NAME##Proj(sampler##NAME##Shadow sampler, vec4 coord, float bias) { return textureProj(sampler, coord, bias); } \
    [ForceInline] SLOPED vec4 shadow##NAME##Lod(sampler##NAME##Shadow sampler, vec3 coord, float lod) { return textureLod(sampler, coord, lod); } \
    [ForceInline] SLOPED vec4 shadow##NAME##ProjLod(sampler##NAME##Shadow sampler, vec4 coord, float lod) { return textureProjLod(sampler, coord, lod); }

EARLIER_SHADOW(1D)
EARLIER_SHADOW(2D)
