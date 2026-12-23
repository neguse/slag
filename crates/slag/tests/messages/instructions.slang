// Declarations that only the compiler could fill in.

__intrinsic_op(cmpGT) bool greater<T>(T x, T y);
__intrinsic_op(retain) int hold(int x);
__intrinsic_op(cmpGT) bool wrong_count(int x);
__intrinsic_op(add) int failing(int x, int y) throws int;
[Differentiable] __intrinsic_op(mul) float3 scale(float a, float3 b);

struct Pair
{
    int a;
    int b;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Pair p = { 1, 2 };
    bool fine = greater(1.0, 2.0);
    bool b = greater(p, p);
    int n = hold(3);
    bool c = wrong_count(3);
    do { n = try failing(1, 2); } catch { }
    float3 d = fwd_diff(scale)(diffPair(1.0), diffPair(float3(1.0))).d;
}
