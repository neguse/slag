// What the fields of a struct give comes before its generic constructors, and before those of extensions that need an argument.
struct Own
{
    int a = 3;
    int b = 4;
    __init<T : IFloat>(T x) { a = 8; }
    __init<let N : int = 6>() { a = N; }
}
struct Zero { int a; int b; __init<T : IFloat>(T x) { a = 8; b = 9; } }
struct Box<T> { int a = 3; T b; __init<U : IFloat>(U x) { a = 8; b = {}; } }
struct Other { int a = 3; int b; }
extension Other { __init(float2 x) { a = int(x.x); b = 1; } }
// Without generic parameters, the one of the extension has the last word.
struct Free { int a = 3; }
extension Free { __init(int x = 5) { a = x; } }
// Nothing can take the place of the texture, so only the constructor is left.
struct Picture { int a = 3; Texture2D image; __init<let N : int = 6>() { a = N; } }

int sum(Other v) { return v.a + v.b; }

void main()
{
    Own a = Own();
    Own b = {};
    Own c = Own(1.5);
    printf("%d %d %d\n", a.a, b.a, c.a);
    printf("%d %d %d\n", Zero().b, Zero(1.5).b, Box<int>().a);
    printf("%d %d %d\n", sum(Other()), sum(Other(float2(7))), sum({}));
    Free e;
    Free f = {};
    printf("%d %d %d %d\n", e.a, f.a, Free().a, Free(2).a);
    printf("%d\n", Picture().a);
}
