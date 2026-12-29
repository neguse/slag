#version 450
// Words before a declaration that only GLSL has.
layout(location = 0) smooth in vec3 known;
layout(location = 1) invariant out vec4 color;
invariant layout(location = 2) out vec4 second;
layout(location = 2) patch in vec4 of_patch;
workgroupcoherent buffer Counts { uint count; };
layout(location = 3) perprimitiveEXT in vec4 of_primitive;
layout(location = 4) nonuniformEXT in vec4 of_thread;
perviewNV vec4 of_view;
layout(location = 5) pervertexEXT in vec4 of_corners[3];
subroutine vec4 other(vec4 x) { return x; }
invariant color;
invariant gl_Position, second;
precise color;
out gl_PerVertex { precise vec4 gl_Position; };
// The name of a type is not such a word.
struct patch { vec4 value; };
struct smooth { vec4 value; };
vec4 take(patch first, smooth second) { patch third = first; return third.value + second.value; }
[shader("fragment")]
void main() { color = vec4(known, 1.0); }
