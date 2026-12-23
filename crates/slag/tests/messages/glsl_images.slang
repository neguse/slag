#version 450
// Words about memory at images, and where they mean nothing.
layout(binding = 0, r32ui) coherent uniform uimage2D shared_image;
layout(binding = 1, r32ui) readonly uniform uimage2D source;
layout(binding = 2, r32ui) restrict uniform uimage2D alone;
buffer Block
{
    struct Inner { readonly int value; } inner;
};
void plain(uimage2D image) {}
void reads(readonly uimage2D image) { plain(image); }
void number(writeonly int value) {}
[numthreads(1, 1, 1)]
void main()
{
    coherent int local = 0;
    plain(shared_image);
    plain(source);
    plain(alone);
    reads(source);
    reads(shared_image);
    imageAtomicAdd(shared_image, ivec2(0), 1u);
}
