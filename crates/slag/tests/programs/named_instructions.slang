// Functions without a body that stand for instructions of upstream, as headers for several languages declare them.

__intrinsic_op(cmpGT) vector<bool, N> greaterThan<T, let N : int>(vector<T, N> x, vector<T, N> y);
__intrinsic_op(cmpGE) vector<bool, N> greaterThanEqual<T, let N : int>(vector<T, N> x, vector<T, N> y);
__intrinsic_op(cmpLT) vector<bool, N> lessThan<T, let N : int>(vector<T, N> x, vector<T, N> y);
__intrinsic_op(cmpLE) vector<bool, N> lessThanEqual<T, let N : int>(vector<T, N> x, vector<T, N> y);
__intrinsic_op(cmpEQ) vector<bool, N> equal<T, let N : int>(vector<T, N> x, vector<T, N> y);
__intrinsic_op(cmpNE) vector<bool, N> notEqual<T, let N : int>(vector<T, N> x, vector<T, N> y);
__intrinsic_op(add) T sum<T>(T x, T y);
__intrinsic_op(sub) T difference<T>(T x, T y);
__intrinsic_op(mul) T product<T>(T x, T y);
__intrinsic_op(div) T quotient<T>(T x, T y);
__intrinsic_op(neg) T opposite<T>(T x);
__intrinsic_op(irem) int rest(int x, int y);
__intrinsic_op(frem) float rest(float x, float y);
__intrinsic_op(shl) uint up(uint x, uint y);
__intrinsic_op(shr) int down(int x, int y);
__intrinsic_op(and) int both(int x, int y);
__intrinsic_op(or) int either(int x, int y);
__intrinsic_op(xor) int one(int x, int y);
__intrinsic_op(bitnot) int inverted(int x);
__intrinsic_op(logicalAnd) bool all_of(bool x, bool y);
__intrinsic_op(logicalOr) bool any_of(bool x, bool y);

void show(bool3 b)
{
    printf("%d%d%d ", int(b.x), int(b.y), int(b.z));
}

void main()
{
    float3 a = float3(1, 2, 3);
    float3 b = float3(3, 2, 1);
    show(greaterThan(a, b));
    show(greaterThanEqual(a, b));
    show(lessThan(a, b));
    show(lessThanEqual(a, b));
    show(equal(a, b));
    show(notEqual(a, b));
    show(greaterThan(int3(a), int3(b)));
    printf("\n%d %d %d %d %d\n", sum(7, 2), difference(7, 2), product(7, 2), quotient(7, 2), opposite(7));
    printf("%f %f %f\n", sum(a, b).x, quotient(1.0, 4.0), opposite(b).z);
    printf("%d %f %u %d\n", rest(-7, 3), rest(-7.5, 2.0), up(3, 4), down(-16, 2));
    printf("%d %d %d %d\n", both(12, 10), either(12, 10), one(12, 10), inverted(5));
    printf("%d %d\n", int(all_of(true, false)), int(any_of(true, false)));
}
