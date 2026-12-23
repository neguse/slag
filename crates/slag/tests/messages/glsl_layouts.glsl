#version 450
layout(local_size_x = 0, local_size_y = 4) in;
layout(local_size_z) in;
layout(triangles) in;
layout(binding = 0, row_major) uniform Settings { mat4 view; } settings;
layout(binding = 1, bank = 3) buffer Numbers { layout(offset = 16) int number; } numbers;
layout(push_constant) uniform Pushed { layout(offset = 64) vec4 shift; } pushed;
void main() { numbers.number = 1; }
