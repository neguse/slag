struct Pair { int a; int b; }
groupshared int numbers[4];
groupshared Pair pair;
groupshared int4 vec;
void fill(groupshared int[4] all, int n) { for (int i = 0; i < n; i++) all[i] = i; }
int sum(const groupshared int[4] all) { return all[0] + all[1]; }
void one(groupshared int x) { x = 1; }
void two(const groupshared int2 x) {}
void any(__ref int x) { x = 2; }
void forward(groupshared int[4] all) { fill(all, 2); one(all[1]); any(all[2]); }
void copied(inout groupshared int[4] all) {}
void borrowed(__constref groupshared int[4] all) {}
void fixed(const groupshared int[4] all) { all[0] = 1; fill(all, 1); sum(all); InterlockedAdd(all[0], 1); }
int* wrong(groupshared int[4] all) { return __getAddress(all[1]); }
Ptr<int, Access.ReadWrite, AddressSpace.GroupShared> right(groupshared int[4] all) { return __getAddress(all[1]); }
interface IFill { void go(groupshared int[4] all); void any(__ref int[4] all); }
struct Exact : IFill { void go(groupshared int[4] all) {} void any(__ref int[4] all) {} }
struct Wide : IFill { void go(__ref int[4] all) {} void any(__ref int[4] all) {} }
struct Narrow : IFill { void go(groupshared int[4] all) {} void any(groupshared int[4] all) {} }
struct Static { int v; int f(int x) { return x; } int f(float x) { return 0; } static int g() { return this.v + this.f(1); } static int h() { return f(1); } }

[numthreads(1, 1, 1)]
void main()
{
    int local[4];
    Pair own;
    fill(numbers, 4);
    forward(numbers);
    one(pair.b);
    one(vec.x);
    fill(local, 4);
    one(own.a);
    two(vec.xy);
}
