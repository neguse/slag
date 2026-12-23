#version 450
// Constructors and lengths of GLSL.
layout(binding = 0) uniform sampler2D images[];
[numthreads(1, 1, 1)]
void main()
{
    mat3 identity = mat3(1.0);
    mat3 none = mat3(0.0);
    float two[2] = float[](1.0);
    float three[3] = float[3](1.0, 2.0, 3.0, 4.0);
    mat4 larger = mat4(none);
    int count = images.length();
}
