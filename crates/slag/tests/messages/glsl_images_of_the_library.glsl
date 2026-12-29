#version 450
layout(binding = 0, r32ui) readonly uniform uimage2D source;
layout(binding = 1, r32ui) writeonly uniform uimage2D target;
layout(binding = 2, r32ui) coherent volatile restrict uniform uimage2D both;
layout(binding = 3) buffer Seen { uvec4 seen; };
void put(writeonly uimage2D image) { seen = imageLoad(image, ivec2(0)); }
[numthreads(1, 1, 1)]
void main()
{
    imageStore(source, ivec2(0), uvec4(1u));
    seen = imageLoad(target, ivec2(0));
    imageAtomicAdd(source, ivec2(0), 1u);
    imageAtomicMax(target, ivec2(0), 1u);
    // All of these are right.
    seen = imageLoad(source, ivec2(0)) + imageLoad(both, ivec2(0));
    imageStore(target, ivec2(0), seen);
    imageStore(both, ivec2(0), uvec4(imageAtomicAdd(both, ivec2(0), 1u)));
    seen.xy = uvec2(imageSize(source) + imageSize(target) + imageSize(both));
}
