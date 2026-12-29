// targets: metal-3.1
void twice(inout int x) { x *= 2; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uniform RWStructuredBuffer<int> result)
{
    int a = result[0];
    int2 v = a;
    (a += 1) += 2;
    (++a)++;
    ++a -= 3;
    (v *= 2).x = 1;
    twice(a += 1);
    (a = 1) += 2;
    result[0] = a + v.x + v.y;
}
