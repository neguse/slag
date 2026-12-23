#lang 2026

int next(int x) { return x + 1; }
int square(int x) { return x * x; }

int apply(functype(int) -> int f, int x) { return f(x); }

struct Holder { functype(int) -> int f; }

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    result[0] = apply(id.x > 1 ? next : square, 2);
    Holder h = { next };
    result[1] = apply(h.f, 2);
}
