// Mistakes with values of interfaces that the checker finds.
interface IShape { float area(); bool same(This other); static int count(); }
interface IEmpty { }
interface IHasKind { associatedtype Kind; }
interface IRound : IShape, IHasKind { }
struct Disc : IShape { float r; float area() { return r; } bool same(Disc d) { return d.r == r; } static int count() { return 1; } }
struct Plain { float r; }

float measure<T : IShape>(T t) { return t.area(); }
float size_of<T>() { return 1; }
T made<T : IShape>() { return T(); }
void replace(inout IShape s) { s = Disc(1); }

float wrong(IShape a, IShape b, Plain p)
{
    a.same(b);
    IShape c = p;
    int n = IShape.count() + IRound.count();
    float f = IRound.area();
    IRound.Kind kind = 1;
    made<IShape>();
    replace(Disc(2));
    IShape empty = {};
    return measure(p);
}

[anyValueSize(40000)] interface ILarge { int get(); }
struct Slots { IShape item; __subscript(int i) -> IShape { ref { return item; } } }
dyn struct Marked { int x; }
interface IAll : IShape & IMissing { }

struct Small : Plain { int n; }
void tests<T, U>(T t, Plain p, IShape s) where optional T : IShape where optional U : IShape
{
    t.area();
    if (U is IShape)
        t.area();
    measure(t);
    bool wrong = T is IEmpty;
    wrong = p is Disc;
    wrong = p is Small;
    wrong = s is IEmpty;
    let c = s as IEmpty;
    let d = p as Disc;
}

interface IItem { int id(); }
interface IMaker { associatedtype Item : IItem; Item make(); }
IMaker maker();
static let produced = maker().make();
static let source = maker();
source.Item take(source.Item i) { return i; }
interface ISelf { __constraint This : IItem; }
void local_types()
{
    struct Item : IItem { int n; }
    struct Unknown { Missing m; }
}
