// Two declarations that fit equally well.
struct Any { int x; }
int chosen<T>(vector<T, 3> v) { return 1; }
int chosen<T, let N : int>(vector<T, N> v) { return 2; }
[OverloadRank(1)] int ranked<T, let N : int>(vector<T, N> v) { return 2; }
int ranked<T>(vector<T, 3> v) { return 1; }

interface IWide<let N : int> { }
extension<T, let N : int> vector<T, N> : IWide<N> { }
struct Made { int x; }
extension Made { __implicit_conversion(100) __init<T : IFloat, let N : int>(T v) where T : IWide<N> { x = 2; } }
extension Made { __implicit_conversion(100) __init<T : IFloat>(T v) { x = 1; } }

interface ILeft { }
interface IRight { }
extension float3 : ILeft { }
extension float3 : IRight { }
struct Torn { int x; }
extension Torn { __implicit_conversion(100) __init<T : ILeft>(T v) { x = 1; } }
extension Torn { __implicit_conversion(100) __init<T : IRight>(T v) { x = 2; } }

int made(Made m) { return m.x; }
int torn(Torn t) { return t.x; }
void main()
{
    float3 v = 1;
    int a = chosen(v) + ranked(v);
    int b = made(v);
    int c = torn(v);
}
