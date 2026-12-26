// What a program calculates itself when a function is followed backwards has to fit to that function.
float plain(float x) { return x * x; }
float other(float x) { return x * x; }
float third(float x) { return x * x; }
float fourth(float x) { return x * x; }
float fifth(float x) { return x * x; }
float sixth(float x) { return x * x; }
float seventh(float x) { return x * x; }
float whole(float x, int k) { return x * k; }
T cube<T : IArithmetic>(T x) { return x * x * x; }

struct Empty { float a; }
__func_extension __apply(plain)(float x) -> Tuple<float, Empty> { return makeTuple(x * x, Empty(x * 2)); }

struct TakesTwo { float a; void operator()(out float dx, float2 d) { dx = a * d.x; } }
__func_extension __apply(other)(float x) -> Tuple<float, TakesTwo> { return makeTuple(x * x, TakesTwo(x * 2)); }

struct GivesNothing { float a; void operator()(float dx, float d) { } }
__func_extension __apply(third)(float x) -> Tuple<float, GivesNothing> { return makeTuple(x * x, GivesNothing(x * 2)); }

struct Answers { float a; float operator()(out float dx, float d) { dx = a * d; return dx; } }
__func_extension __apply(fourth)(float x) -> Tuple<float, Answers> { return makeTuple(x * x, Answers(x * 2)); }

struct Right { float a; void operator()(out float dx, float d) { dx = a * d; } }
__func_extension __apply(fifth)(float x) -> Tuple<int, Right> { return makeTuple(1, Right(x * 2)); }
__func_extension __apply(whole)(float x, int k) -> Tuple<float, Right> { return makeTuple(x * k, Right(k)); }

__func_extension bwd_diff(sixth)(DifferentialPair<float> x, float d) -> void { }
__func_extension fwd_diff(seventh)(DifferentialPair<float> x) -> float { return 1; }

struct Left { float a; float operator()(float x, float y) { return x; } }
__func_extension<T : IFloat, U : IFloat> __apply(cube<T>)(T x) -> Tuple<T, Left> { return makeTuple(x, Left(1)); }

float all(float x)
{
    var p = diffPair(x, 0.0);
    bwd_diff(plain)(p, 1.0);
    bwd_diff(other)(p, 1.0);
    bwd_diff(third)(p, 1.0);
    bwd_diff(fourth)(p, 1.0);
    bwd_diff(fifth)(p, 1.0);
    bwd_diff(whole)(p, 1, 1.0);
    return fwd_diff(seventh)(p).d;
}
