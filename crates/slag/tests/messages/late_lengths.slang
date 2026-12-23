// Only the length of an array can follow from what the host sets later. Everything else has to be known here.

[SpecializationConstant] const int COUNT = 4;
[SpecializationConstant] const float SCALE = 2;

struct List<let N : int> { float all[N]; }
struct Pair { int x; }
static const Pair PAIR = { 3 };
int number<let N : int>() { return N; }
int next(int n) { return n + 1; }

void as_arguments()
{
    number<COUNT>();
    List<COUNT> list;
    vector<float, COUNT> v;
    Array<float, COUNT> a;
}
enum Choice { First = COUNT }
void as_label(int i)
{
    switch (i) { case COUNT: break; }
}
void as_condition()
{
    static_assert(COUNT > 2, "too few");
}

// The length has to be a calculation that a driver can do.
void lengths(int i)
{
    int changes = COUNT;
    float from_variable[changes];
    float from_function[next(COUNT)];
    float from_library[max(COUNT, 3)];
    float from_member[PAIR.x];
    float from_float[int(SCALE)];
}

// Nobody knows here how many values these take, and whether they have the same length.
void values()
{
    float a[COUNT] = { 1, 2, 3 };
    float b[COUNT + 1] = a;
    float c[4] = a;
}
