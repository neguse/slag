// Structs that are numbers, with methods of their own.
__intrinsic_type(UInt)
struct Id
{
    __init(uint value) { this = __slang_noop_cast<Id>(value); }
    __intrinsic_op(0) int get();
    __intrinsic_op(0) uint raw();
    bool isNone() { return raw() == 0xFFFFFFFFu; }
    static const Id nothing = Id(0xFFFFFFFFu);
    Id next() { return Id(raw() + 1); }
}
__intrinsic_type(Float)
struct Meters
{
    __init(float value) { this = __slang_noop_cast<Meters>(value); }
    __intrinsic_op(0) float raw();
}
__intrinsic_op(add) Meters operator+(Meters a, Meters b);
__intrinsic_op(cmpLT) bool operator<(Meters a, Meters b);

__intrinsic_type(Int16)
struct Plain { __intrinsic_op(0) int16_t get(); }

struct Pair { Id id; Meters length; }

void show(Id id) { printf("%d %d\n", id.get(), int(id.isNone())); }

void main()
{
    Id a = Id(4);
    show(a);
    show(a.next());
    show(Id.nothing);
    Id none;
    Plain zero = {};
    printf("%d\n", zero.get());
    Pair p = { a, Meters(1.5) };
    p.length = p.length + Meters(2);
    printf("%f %d\n", p.length.raw(), int(p.length < Meters(4)));
    Id all[2] = { Id(1), Id(2) };
    all[1] = all[1].next();
    printf("%d %d\n", all[0].get(), all[1].get());
    printf("%d %d\n", int(sizeof(Id)), int(sizeof(Pair)));
}
