// HLSL gives such a number to every part, and Slang reads it as a list with one element.

struct Pair
{
    int first;
    int second;
};
struct Nested
{
    Pair pair;
    float weight;
};

float sum(float values[3]) { return values[0] + values[1] + values[2]; }

float main_(int n)
{
    Pair one = (Pair)1;
    Pair variable = (Pair)n;
    Nested nested = (Nested)2;
    float all = sum((float[3])1.5) + sum((float[3])n);

    // These mean the same in both languages.
    Pair zero = (Pair)0;
    Pair again = (Pair)one;
    float3 vector_ = (float3)1;
    float single[1] = (float[1])3;
    return all + sum((float[3])0) + zero.first + again.second + vector_.y + single[0] + variable.second + nested.weight;
}
