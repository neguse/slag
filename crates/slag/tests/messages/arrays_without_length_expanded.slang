// What an array of numbers needs for its place in memory depends on its length.
struct Numbers { float all[]; __init(float a[]) { all = a; } float at(int i) { return all[i]; } }
void copy(out float to[], float from[]) { to = from; }
RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    float three[3] = { 1, 2, 3 };
    float four[4];
    float other[3];
    copy(other, three);
    copy(four, three);
    result[0] = Numbers(three).at(1) + four[0] + other[0];
}
