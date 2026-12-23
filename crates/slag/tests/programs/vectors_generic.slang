// Vectors whose elements are known only by an interface, made from vectors of other numbers.
vector<T, 2> f<T : __BuiltinFloatingPointType>(double2 p) { return vector<T, 2>(p); }
vector<T, 2> g<T : __BuiltinFloatingPointType>(float2 p) { return p; }
vector<T, 2> h<T : __BuiltinIntegerType>(float2 p) { return p; }
vector<T, 2> k<T : __BuiltinFloatingPointType>(int2 p) { return vector<T, 2>(p); }
float2 l<T : __BuiltinFloatingPointType>(vector<T, 2> p) { return float2(p) + float2(k<T>(int2(p))); }
void main()
{
    printf("%g %g %d %g\n", f<float>(double2(1.5, 2.5)).x, g<half>(float2(0.5)).y, h<int>(float2(2.75, -1)).x, l<double>(double2(4, 2.5)).y);
}
