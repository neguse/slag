RWStructuredBuffer<int> result;
RWTexture2D<int> image;
groupshared int hits;
static int own;

[noinline] void count(inout int n) { InterlockedAdd(n, 1); }
[noinline] void forward(inout int n) { InterlockedMax(n, 2); }
void both(inout int n) { forward(n); }

[shader("compute")]
[numthreads(4, 1, 1)]
void main(int2 at : SV_DispatchThreadID)
{
    int local = 0;
    int list[2] = { 0, 0 };
    count(hits);
    count(result[1]);
    InterlockedAdd(local, 1);
    InterlockedOr(list[at.x % 2], 1);
    InterlockedAdd(own, 1);
    both(image[at]);
    result[0] = local + list[0] + own;
}
