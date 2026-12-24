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

interface INamed { int name(); }
interface ITitled : INamed {}
struct Book : ITitled {}
