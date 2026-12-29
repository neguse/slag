#version 450
// What GLSL says in 'layout(...)', and Slang in another way.
layout(row_major) uniform Rows { mat4 rows; };
layout(column_major) uniform Columns { mat4 columns; };
layout(buffer_reference, buffer_reference_align = 16) buffer Far { vec4 value; };
layout(vertices = 3) out;
layout(points, lines, lines_adjacency, triangles, triangles_adjacency, invocations = 2) in;
layout(line_strip, triangle_strip, max_vertices = 3, max_primitives = 1) out;
layout(quads, isolines, equal_spacing, fractional_even_spacing, fractional_odd_spacing, cw, ccw, point_mode) in;
layout(origin_upper_left, post_depth_coverage, full_quads, quad_derivatives, pixel_interlock_ordered) in;
layout(depth_any, depth_less, depth_greater) out;
layout(xfb_buffer = 0, xfb_offset = 0, xfb_stride = 16) out;
layout(component = 1) out;
layout(somewhere = 1) out;
[numthreads(1, 1, 1)]
void main() {}
