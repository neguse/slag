// WGSL has no arrays of textures.

export float4 read(Texture2D<float4> images[4], uint i, uint2 at) { return images[i][at]; }
export float4 any(Texture2D<float4> images[], uint i, uint2 at) { return images[i][at]; }

struct Material { Texture2D<float4> color; float scale; }
export float4 several(Material materials[2], uint i, uint2 at) { return materials[i].color[at] * materials[i].scale; }
