// `__hasDiffTypeInfo` asks for a function, and `__apply` for a call.
__func_extension fwd_diff(square)(DifferentialPair<float> x) -> DifferentialPair<float>
{
    return x;
}
float square(float x) { return x * x; }

struct Plain { }

T first<T>(T x) where __hasDiffTypeInfo(T) { return x; }
void second<T>() where __hasDiffTypeInfo(T) { }
void third<T>(T x) where __hasDiffTypeInfo(T) { first(x); }

void main()
{
    first(square);
    third(square);
    first(Plain());
    second<int>();
    let f = __apply(square);
}
