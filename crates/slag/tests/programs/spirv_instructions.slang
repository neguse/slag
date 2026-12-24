// Functions that are one instruction of SPIR-V. A CPU runs those that a block may have there too.

[[vk::spirv_instruction(13, "GLSL.std.450")]]
T sine<T>(T a);

[[vk::spirv_instruction(128)]]
int sum(int a, int b);

[[vk::spirv_instruction(81)]]
float part(float3 a, constexpr int at);

[[vk::spirv_instruction(35, "GLSL.std.450")]]
float split(float a, out float whole);

[[vk::spirv_instruction(62)]]
void set(__ref int to, int value);

// The author says what happens elsewhere.
[[vk::spirv_instruction(128)]]
int product(int a, int b)
{
    return a * b;
}

struct Pair
{
    int first;

    [[vk::spirv_instruction(126)]]
    static int negative(int a);
}

void main()
{
    printf("%f %f\n", sine(0.0), sine(float2(0, 0)).y);
    printf("%d %f\n", sum(2, 3), part(float3(1, 2, 3), 2));
    float whole;
    float rest = split(2.25, whole);
    int numbers[2] = { 1, 2 };
    set(numbers[1], 9);
    printf("%f %f %d\n", rest, whole, numbers[1]);
    printf("%d %d\n", product(6, 7), Pair.negative(4));
}
