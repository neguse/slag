module parts;
import shapes;

public struct Box : INamed
{
    public typealias Data = int2;
    public static const int parts = 4;
    public static int id() { return 77; }
    public float w;
    public float area(float scale) { return w * scale; }
    public property float width { get { return w; } set { w = newValue; } }
    public __subscript(int i) -> float { get { return w + i; } }
    public Data data() { return int2(int(w), 1); }
    public int name() { return 5; }
}
export struct Shape : INamed = Box;

public struct Many<T : IArithmetic, let N : int> : IShape
{
    public typealias Data = T;
    public static const int parts = N * 2;
    public static int id() { return N; }
    public T items[N];
    public float area(float scale) { return N * scale; }
    public property float width { get { return N; } set { } }
    public __subscript(int i) -> float { get { return i; } }
    public Data data() { return items[N - 1]; }
}
export struct Pair<T : IArithmetic, let N : int> : IShape = Many<T, N + 1>;

export struct Config
{
    int a = 2;
    float b = 2.5;
    static const int size = 6;
    int sum() { return a * 100 + int(b * 10); }
    property int twice { get { return a * 20; } }
}

export struct Counter
{
    int start = 2;
    float step = 2.5;
    __init(int x, float y = 8) { start = x * 2; step = y * 2; }
    int get(int plus = 20) { return start + plus; }
}

export T pick<T : IArithmetic>(T a, T b) { return b; }
export Shape makeShape() { Shape b = {}; b.width = 3; return b; }
export int add(int x, int y = 4) { return x * y; }

namespace settings
{
    export static const int count = 3;
    export float weight(int i) { return i + 1; }
    export static const Mode mode = Mode.Slow;
}
