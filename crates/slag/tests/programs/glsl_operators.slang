// The operators of GLSL on vectors and matrices, which the module with its names brings into any file.
import glsl;

static int count = 0;
mat2x3 counted(mat2x3 m) { count = count * 10 + 1; return m; }
vec2 counted(vec2 v) { count = count * 10 + 2; return v; }

void main()
{
    // Two columns with three numbers each.
    mat2x3 m = mat2x3(1.0, 2.0, 3.0, 4.0, 5.0, 6.0);
    mat3x2 n = mat3x2(1.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    vec3 v = m * vec2(1.0, 10.0);
    vec2 w = vec3(1.0, 10.0, 100.0) * m;
    printf("%.0f %.0f %.0f, %.0f %.0f\n", v.x, v.y, v.z, w.x, w.y);
    mat3 p = m * n;
    mat2 q = n * m;
    printf("%.0f %.0f %.0f %.0f\n", p[0][1], p[2][0], q[0][1], q[1][0]);
    mat2 s = mat2(1.0, 2.0, 3.0, 4.0);
    s *= mat2(0.0, 1.0, 1.0, 0.0);
    vec2 t = vec2(1.0, 10.0);
    t *= s;
    printf("%.0f %.0f %.0f %.0f, %.0f %.0f\n", s[0].x, s[0].y, s[1].x, s[1].y, t.x, t.y);
    // The operands are computed from left to right, although the product takes them the other way round.
    vec3 u = counted(m) * counted(vec2(1.0, 1.0));
    printf("%d %.0f\n", count, u.z);
    printf("%d %d %d\n", int(v == v), int(ivec2(1, 2) == ivec2(1, 3)), int(ivec2(1, 2) != ivec2(1, 3)));
    printf("%d %d\n", int(bvec2(true, false) == bvec2(true, false)), int(vec2(1.0, 2.0) == ivec2(1, 2)));
    mat2 e = 2.0 * s + s / 2.0 - s;
    printf("%.1f %.1f\n", e[0][0], e[1][1]);
}
