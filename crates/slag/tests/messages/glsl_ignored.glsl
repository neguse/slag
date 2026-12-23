#version 460
// Upstream accepts all of this, but it does not do what GLSL says.
layout(push_constant) buffer Pushed { vec4 color; } pushed;
layout(shaderRecordEXT, std430) readonly buffer Record { vec4 color; } record;
in float gl_ClipDistance[2];
out int gl_SampleMask[1];
in vec4 gl_Position;

// These mean the same in both.
layout(push_constant) uniform Constants { vec4 color; } constants;
layout(shaderRecordEXT) uniform Hit { vec4 color; } hit;
in float gl_CullDistance[2] : SV_CullDistance;
layout(location = 0) out vec4 result;

void main() { result = pushed.color + record.color + constants.color * gl_ClipDistance[0]; }
