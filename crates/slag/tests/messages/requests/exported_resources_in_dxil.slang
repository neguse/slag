// Functions of Direct3D have no way to take a resource.

struct Surface { Texture2D<float4> color; float scale; }

export float4 reads(Texture2D<float4> image, uint2 at) { return image[at]; }
export float4 scaled(Surface surface, uint2 at) { return surface.color[at] * surface.scale; }
