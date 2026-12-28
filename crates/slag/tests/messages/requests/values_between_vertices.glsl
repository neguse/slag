#version 450
layout(location = 0) in vec4 color;
layout(location = 0) out vec4 painted;

void main()
{
    painted = interpolateAtCentroid(1.0) + color;
}
