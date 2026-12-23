#version 450
#extension GL_EXT_debug_printf : enable

// What is written differently in GLSL than in Slang.

precision highp float;

const float weights[3] = float[](0.5, 0.25, 0.125);
const int SIZE = 2 * 2;
int calls = 0;
mat2 turn;

struct Light
{
    vec3 color;
    float power;
};

float sum(const float values[3]);
void split(in vec4 v, out vec2 a, inout vec2 b);

int next()
{
    calls += 1;
    return calls;
}

float sum(const float values[3])
{
    float all = 0.0;
    for (int i = 0; i < values.length(); i++)
        all += values[i];
    return all;
}

void split(in vec4 v, out vec2 a, inout vec2 b)
{
    a = v.xy;
    b += v.zw;
}

void arrays()
{
    float a[3] = weights;
    a[1] = 4.0;
    printf("arrays %.3f %.3f %d\n", sum(a), sum(float[3](1.0, 2.0, 3.0)), a.length());
    vec2 pairs[2] = vec2[](vec2(1.0), vec2(2, 3));
    int numbers[SIZE];
    for (int i = 0; i < SIZE; ++i)
        numbers[i] = i * i;
    float x = 1.0, y[2] = float[](3.0, 4.0), z = x + y[1];
    printf("%.1f %d %.1f\n", pairs[1].y, numbers[SIZE - 1], z);
}

void constructors()
{
    vec4 v = vec4(1.0, 2.0, 3.0, 4.0);
    vec3 cut = vec3(v);
    vec2 less = vec2(cut);
    vec4 joined = vec4(less, vec2(7.0, 8.0));
    vec4 mixed = vec4(5, less, 6);
    printf("constructors %.1f %.1f %.1f %.1f %.1f\n", cut.z, less.y, joined.z, mixed.x, mixed.w);
    mat2 columns = mat2(vec2(1.0, 2.0), vec2(3.0, 4.0));
    mat2 numbers = mat2(1.0, 2.0, 3.0, 4.0);
    mat3 smaller = mat3(mat4(v, v * 2.0, v * 3.0, v * 4.0));
    printf("%.1f %.1f %.1f\n", columns[1][0], numbers[0][1], smaller[2][1]);
    Light light = Light(vec3(0.5), 2.0);
    Light lights[2] = Light[](light, Light(vec3(1.0, 2.0, 3.0), 4.0));
    printf("%.1f %.1f\n", light.power, lights[1].color.z);
}

void products()
{
    mat2 m = mat2(1.0, 2.0, 3.0, 4.0);
    vec2 v = vec2(1.0, 10.0);
    vec2 right = m * v, left = v * m;
    mat2 square = m * m;
    turn = m;
    turn[0] = v;
    printf("products %.1f %.1f %.1f %.1f %.1f\n", right.x, right.y, left.x, square[0][1], turn[0].y);
    mat2x3 wide = mat2x3(1.0, 2.0, 3.0, 4.0, 5.0, 6.0);
    vec3 three = wide * v;
    mat3x2 turned = transpose(wide);
    printf("%.1f %.1f\n", three.z, turned[2][1]);
}

void conversions()
{
    uint u = 3;
    float f = 2 * u;
    vec2 v = ivec2(1, 2);
    v *= 2;
    bvec2 b = lessThan(v, vec2(3.0));
    printf("conversions %d %.1f %.1f %d %d\n", u, f, v.y, int(any(b)), int(all(b)));
    printf("%d %d\n", int(vec2(1.0) == vec2(1.0)), int(ivec3(1, 2, 3) != ivec3(1, 2, 4)));
}

// Without a letter behind it, a number of 32 bits is an `int` also when its highest bit is set.
void literals(int n)
{
    uint h = 0x811C9DC5;
    h = (h ^ 0xdeadbeef) * 0x9E3779B9;
    printf("literals %u %d %d\n", h, 0xffffffff >> 1, 3000000000 / 2);
    printf("%d %d %d\n", int(n > 0xfffffff0), int(uint(n) > 0xfffffff0u), int(0x80000000 < 0));
    printf("%.1f %.1f\n", float(0xffffffff), float(0xffffffffu));
}

void statements(int n)
{
    switch (n)
    {
    case 0:
    case 1:
        printf("small\n");
        break;
    default:
        printf("large\n");
    }
    vec2 a, b = vec2(1.0);
    split(vec4(1.0, 2.0, 3.0, 4.0), a, b);
    printf("%.1f %.1f %.1f\n", a.y, b.x, b.y);
}

void main()
{
    next();
    arrays();
    constructors();
    products();
    conversions();
    literals(5);
    statements(next());
    statements(0);
    printf("calls %d\n", calls);
}
