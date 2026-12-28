// What a file in GLSL has only once.

struct First { float4 color; }
struct Second { float4 color; uint n; }
groupshared First first;
groupshared Second second;
export void starts(uint n) { DispatchMesh(n, 1, 1, first); }
export void starts_more(uint n) { DispatchMesh(n, 1, 1, second); }
