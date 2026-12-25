// A condition that numbers in the source decide is no real branch. A declared constant is there to be changed.
#define TYPES 6
#define FIRST 1
#define SECOND 2
#define HAS(x) ((TYPES & x) != 0)
static const int count = 1;
static const bool wanted = false;
enum Kind { Plain, Striped }
RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    float a, b, c, d, e, f, g, h, i, j;
    if (false) a = 1;
    if (HAS(FIRST)) b = 1;
    if (HAS(SECOND)) c = 1;
    if (TYPES == FIRST) d = 1;
    if (Kind::Plain == Kind::Striped) e = 1;
    if (false && wanted) f = 1;
    if (bool(0)) g = 1;
    if (wanted) h = 1;
    if (count == 2) i = 1;
    if (bool(count) && !wanted) j = 1;
    result[0] = a;
    result[1] = b;
    result[2] = c;
    result[3] = d;
    result[4] = e;
    result[5] = f;
    result[6] = g;
    result[7] = h;
    result[8] = i;
    result[9] = j;
}
