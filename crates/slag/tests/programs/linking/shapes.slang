module shapes;

public interface IShape
{
    associatedtype Data;
    static const int parts;
    static int id();
    float area(float scale = 2);
    property float width { get; set; }
    __subscript(int i) -> float { get; }
    Data data();
}

public interface INamed : IShape
{
    int name();
}

namespace settings
{
    public extern static const int count;
    public extern static const uint mask = 0xF0;
    public extern float weight(int i);
    public enum class Mode { Fast, Slow }
    public extern static const Mode mode = Mode.Fast;
}

// Only its interfaces are known here.
public extern struct Shape : INamed;
public extern struct Pair<T : IArithmetic, let N : int> : IShape;

// Another module can change what this one does, but not its fields.
public extern struct Config
{
    public int a = 1;
    public float b = 1.5;
    public static const int size = 3;
    public int sum() { return a + int(b); }
    public property int twice { get { return a * 2; } }
}

public extern struct Counter
{
    public int start = 1;
    public float step = 1.5;
    public __init(int x, float y = 7) { start = x; step = y; }
    public int get(int plus = 10) { return start + plus; }
}

public struct Holder
{
    public Config inner;
    public int cells[settings.count];
}

public extern T pick<T : IArithmetic>(T a, T b);
public extern Shape makeShape();
public extern int add(int x, int y = 3);
extern int unchanged(int x) { return x + 1; }

public float total(Shape s)
{
    float sum = 0;
    for (int i = 0; i < settings.count; i++)
        sum += s.area() * settings.weight(i);
    return sum;
}

public int half() { return settings.count / 2; }
public int seven() { return unchanged(6); }
public Config makeConfig() { Config c = {9}; return c; }
