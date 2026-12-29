// Reading and writing images, which are the textures that shaders write. A texel always has four components here, whatever the format of the image.
// The words before an image tell which images a function takes: one that does not read says `writeonly`, and one that does not write says `readonly`.

#define NEEDS [require(glsl_spirv, image_loadstore)]

#define SIZE(IMAGE, INTS, UNSIGNED) \
    [ForceInline] [require(glsl_spirv, image_size)] INTS imageSize(readonly writeonly IMAGE image) { return __cast<INTS>(__textureSize<UNSIGNED>(image)); }

#define ACCESS(IMAGE, FOUR, T, PLACE) \
    NEEDS [__op("tex_load")] FOUR imageLoad(readonly IMAGE image, PLACE P); \
    NEEDS [__op("tex_store")] void imageStore(writeonly IMAGE image, PLACE P, FOUR data); \
    NEEDS [__op("tex_atomic.add.device")] T imageAtomicAdd(IMAGE image, PLACE P, T data); \
    NEEDS [__op("tex_atomic.exchange.device")] T imageAtomicExchange(IMAGE image, PLACE P, T data); \
    NEEDS [__op("tex_atomic.min.device")] T imageAtomicMin(IMAGE image, PLACE P, T data); \
    NEEDS [__op("tex_atomic.max.device")] T imageAtomicMax(IMAGE image, PLACE P, T data);
#define BITS(IMAGE, FOUR, T, PLACE) \
    NEEDS [__op("tex_atomic.and.device")] T imageAtomicAnd(IMAGE image, PLACE P, T data); \
    NEEDS [__op("tex_atomic.or.device")] T imageAtomicOr(IMAGE image, PLACE P, T data); \
    NEEDS [__op("tex_atomic.xor.device")] T imageAtomicXor(IMAGE image, PLACE P, T data); \
    NEEDS [__op("tex_atomic.compare_exchange.device")] T imageAtomicCompSwap(IMAGE image, PLACE P, T compare, T data);

// The same for images with several samples, one of which the last number names.
#define SAMPLES_ACCESS(IMAGE, FOUR, T, PLACE) \
    [ForceInline] [require(glsl_spirv, image_samples)] int imageSamples(readonly writeonly IMAGE image) { return __textureSamples(image); } \
    NEEDS [__op("tex_load")] FOUR imageLoad(readonly IMAGE image, PLACE P, int sample); \
    NEEDS [__op("tex_store")] void imageStore(writeonly IMAGE image, PLACE P, int sample, FOUR data); \
    NEEDS [__op("tex_atomic.add.device")] T imageAtomicAdd(IMAGE image, PLACE P, int sample, T data); \
    NEEDS [__op("tex_atomic.exchange.device")] T imageAtomicExchange(IMAGE image, PLACE P, int sample, T data); \
    NEEDS [__op("tex_atomic.min.device")] T imageAtomicMin(IMAGE image, PLACE P, int sample, T data); \
    NEEDS [__op("tex_atomic.max.device")] T imageAtomicMax(IMAGE image, PLACE P, int sample, T data);
#define SAMPLES_BITS(IMAGE, FOUR, T, PLACE) \
    NEEDS [__op("tex_atomic.and.device")] T imageAtomicAnd(IMAGE image, PLACE P, int sample, T data); \
    NEEDS [__op("tex_atomic.or.device")] T imageAtomicOr(IMAGE image, PLACE P, int sample, T data); \
    NEEDS [__op("tex_atomic.xor.device")] T imageAtomicXor(IMAGE image, PLACE P, int sample, T data); \
    NEEDS [__op("tex_atomic.compare_exchange.device")] T imageAtomicCompSwap(IMAGE image, PLACE P, int sample, T compare, T data);

#define SIZES(PREFIX) \
    SIZE(PREFIX##1D, int, uint) \
    SIZE(PREFIX##2D, ivec2, uvec2) \
    SIZE(PREFIX##3D, ivec3, uvec3) \
    SIZE(PREFIX##Cube, ivec2, uvec2) \
    SIZE(PREFIX##1DArray, ivec2, uvec2) \
    SIZE(PREFIX##2DArray, ivec3, uvec3) \
    SIZE(PREFIX##CubeArray, ivec3, uvec3) \
    SIZE(PREFIX##Buffer, int, uint) \
    SIZE(PREFIX##2DMS, ivec2, uvec2) \
    SIZE(PREFIX##2DMSArray, ivec3, uvec3)
#define SHAPES(WHAT, WITH_SAMPLES, PREFIX, FOUR, T) \
    WHAT(PREFIX##1D, FOUR, T, int) \
    WHAT(PREFIX##2D, FOUR, T, ivec2) \
    WHAT(PREFIX##3D, FOUR, T, ivec3) \
    WHAT(PREFIX##Cube, FOUR, T, ivec3) \
    WHAT(PREFIX##1DArray, FOUR, T, ivec2) \
    WHAT(PREFIX##2DArray, FOUR, T, ivec3) \
    WHAT(PREFIX##CubeArray, FOUR, T, ivec3) \
    WHAT(PREFIX##Buffer, FOUR, T, int) \
    WITH_SAMPLES(PREFIX##2DMS, FOUR, T, ivec2) \
    WITH_SAMPLES(PREFIX##2DMSArray, FOUR, T, ivec3)

SIZES(image)
SHAPES(ACCESS, SAMPLES_ACCESS, image, vec4, float)
SIZES(uimage)
SHAPES(ACCESS, SAMPLES_ACCESS, uimage, uvec4, uint)
SHAPES(BITS, SAMPLES_BITS, uimage, uvec4, uint)
SIZES(iimage)
SHAPES(ACCESS, SAMPLES_ACCESS, iimage, ivec4, int)
SHAPES(BITS, SAMPLES_BITS, iimage, ivec4, int)
SIZES(u64image)
SHAPES(ACCESS, SAMPLES_ACCESS, u64image, u64vec4, uint64_t)
SHAPES(BITS, SAMPLES_BITS, u64image, u64vec4, uint64_t)
SIZES(i64image)
SHAPES(ACCESS, SAMPLES_ACCESS, i64image, i64vec4, int64_t)
SHAPES(BITS, SAMPLES_BITS, i64image, i64vec4, int64_t)
