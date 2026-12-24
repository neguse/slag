// A declaration that can be used in more places than a type that it needs.
module exposed_types;

internal struct Secret { int x; }
struct Quiet { int x; }

public Secret first;
public void take(Secret s) { }
public Quiet give() { return Quiet(1); }
public struct Holder {
    public Secret inside;
    public Secret[4] many;
    public property Secret shown { get { return inside; } }
    public __init(Quiet q) { }
    public __subscript(Quiet i) -> int { get { return 1; } }
    private Secret kept;
}
public typealias Alias = Secret;
public interface IShape { Secret area(); }

// No word can make something more visible than what is around it.
struct Inner { public int x; public void f() { } }

extension Quiet { public int g() { return x; } }

private float alone;
private struct Hidden { }
interface IPart { private void part(); }
internal namespace N { public int y; }

struct Safe {
    private int value;
    private __subscript(int i) -> int { get { return value; } }
}
int open(Safe s) { return s.value + s[0]; }
