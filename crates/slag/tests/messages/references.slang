// What a function gets a reference to, and what is lost after it.
struct Meter { int count; [mutating] void add(int n) { count += n; } int get() { return count; } }
[__NonCopyableType] struct Lock { int state; [mutating] void open() { state = 1; } }
struct Holder { Meter meter; }
int read(__ref_readonly int x) { return x; }
int borrow(__constref int x) { return x; }
void write(__ref int x) { x = 1; }
int uses(Meter meter, Meter meters[2], Lock lock, in Holder holder, const Meter fixed, inout Meter kept)
{
    meter.add(1);
    meters[1].add(1);
    holder.meter.add(1);
    fixed.add(1);
    lock.open();
    kept.add(1);
    return meter.get();
}
void main()
{
    int2 pair = 1;
    int number = 1;
    const int fixed = 1;
    float other = 1;
    read(1);
    read(number + 1);
    read(other);
    read(number);
    borrow(number + 1);
    write(1);
    write(fixed);
    write(other);
}
