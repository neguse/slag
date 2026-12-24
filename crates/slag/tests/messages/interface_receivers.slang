interface IStored
{
    property int value { get; [nonmutating] set; }
}
// Setting a field changes the struct around it.
struct Plain : IStored
{
    int value;
}

interface ICounter
{
    void add(inout int total);
    void read(__constref int total);
}
struct Counter : ICounter
{
    // An `inout` can hold what an `out` leaves, so this is right.
    void add(out int total) { total = 1; }
    void read(int total) {}
}
// Nothing that is only read can be handed on to a function that may change it.
interface IReader { void read(const __ref int total[2]); }
struct Writer : IReader { void read(__ref int total[2]) { total[0] = 1; } }

interface INamed { int name(); }
interface ITitled : INamed {}
struct Book : ITitled {}
