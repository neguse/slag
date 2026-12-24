// Structs whose fields give no methods for `IHashable`, and classes that conform to it in only one way.
import slang.collections;

struct Plain
{
    int x;
}

struct Holder : IHashable
{
    int id;
    Plain plain;
    Plain more[2];
}

struct OneMissing : IHashable
{
    Plain plain;
    HashCode getHashCode() { return 0; }
}

struct Wrapper
{
    Plain plain;
}
extension Wrapper : IHashable {}

struct Pair<T, U : IHashable> : IHashable
{
    T first;
    U second;
}

// It says itself what it is.
struct Manual : IHashable
{
    Plain plain;
    bool isIdenticalTo(Manual other) { return plain.x == other.plain.x; }
    HashCode getHashCode() { return plain.x.getHashCode(); }
}

struct Base
{
    int a;
}
struct Derived : Base, IHashable
{
    Plain b;
}

extension SamplerState : IHashable {}

class Thing : IHashable
{
    int value;
}

class Other
{
    int value;
}
extension Other : IHashable {}

interface IKey : IHashable {}
class Indirect : IKey
{
    int value;
}

// A class is a key without saying so.
int find(Dictionary<Other, int> table, Other key, Manual manual)
{
    return table.count + int(manual.getHashCode());
}
int find(Dictionary<Plain, int> table) { return table.count; }
