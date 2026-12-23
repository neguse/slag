// What an interface may ask for, and where `private` means something.
enum Kind { A, B }
interface IValues<T>
{
    int plain;
    static int counted;
    static const float real;
    static const int preset = 4;
    static const uint fine;
    static const Kind kind;
    static const T any;
}
interface IBodies
{
    __init() { }
    property int whole { get { return 1; } }
    property int open { }
    __subscript(int i) -> int { get { return i; } }
    override int again();
    private int hidden();
}
struct Target { private int own; }
extension Target
{
    int added;
    static int shared;
}
private int global;
struct NoOpen : IOpen { }
interface IOpen { property int open { } }
[__NonCopyableType]
struct Once : ICopied { int get() { return 1; } }
interface ICopied { int get(); }
