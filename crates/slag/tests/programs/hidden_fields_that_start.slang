// A struct whose fields are all hidden can still be made from nothing when the type of a field says how it starts.
public struct Starts
{
    public int a;
    public __init() { a = 3; }
}
public struct Zero : IDefaultInitializable
{
    public int a;
    public __init() { a = 4; }
}
public struct ByCall { Starts hidden; public int get() { return hidden.a; } }
public struct ByInterface { Zero hidden; public int get() { return hidden.a; } }
public struct Both { Starts first; Zero second; public int get() { return first.a * 10 + second.a; } }
public struct Holds { public int w; public ByCall v; }
// Neither of the hidden fields says how it starts, so nothing asks their types, which could not even be made here.
public struct Says { public int a = 5; }
public struct Secret { public int a; private __init() { a = 6; } }
public struct Silent { Says first; Secret second; public int shown = 7; public int get() { return first.a * 100 + second.a * 10 + shown; } }
public struct OnlyHidden { Says first[2]; public int get() { return first[1].a; } }
public struct Claims : IDefaultInitializable { public Silent v; public OnlyHidden w; public __init() { } }

void main()
{
    ByCall a = {};
    ByCall b = ByCall();
    ByInterface c = {};
    ByInterface d = ByInterface();
    Both e = {};
    Holds f = { 1 };
    Holds g = Holds(2);
    printf("%d %d %d %d\n", a.get(), b.get(), c.get(), d.get());
    printf("%d\n", e.get());
    printf("%d %d %d %d\n", f.w, f.v.get(), g.w, g.v.get());
    Silent h = {};
    Claims i;
    printf("%d %d %d\n", h.get(), i.v.get(), i.w.get());
}
