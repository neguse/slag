// The host decides how long these arrays are. Without a host, the numbers written here count.

[SpecializationConstant] const int COUNT = 4;
[vk::constant_id(5)] const uint FEW = 3;
[SpecializationConstant] const int16_t SMALL = 2;
static const int MORE = COUNT + 1;
static const int BOTH[2] = { COUNT * 2, 7 };

struct Track
{
    int number;
    float at[COUNT * 2];
    float last() { return at[COUNT * 2 - 1]; }
}
struct Mark { int x = 3; float y = 2; }
struct Marks { Mark all[COUNT]; int number = 7; }

static float shared_by_all[COUNT];
static float zeros[MORE] = {};
static const Track nothing = {};
static Mark marks[FEW] = {};

Track make(int number)
{
    Track t;
    t.number = number;
    for (int i = 0; i < COUNT * 2; i++)
        t.at[i] = i * number;
    return t;
}
void fill(out float a[COUNT], float first)
{
    for (int i = 0; i < COUNT; i++)
        a[i] = first + i;
}
// The length is found from the argument, as with any other array.
float sum<let N : int>(float a[N])
{
    float all = 0;
    for (int i = 0; i < N; i++)
        all += a[i];
    return all;
}
float[COUNT] doubled(float a[COUNT])
{
    float b[COUNT] = a;
    for (int i = 0; i < COUNT; i++)
        b[i] *= 2;
    return b;
}
float defaults<let N : int>(int i)
{
    Mark some[N] = {};
    return some[i].y + some[N - 1].x;
}

// What the program computes when it starts decides nothing about the numbers of the host.
interface IRows { static const int rows; }
int asked() { return 3; }
struct Asked : IRows { static const int rows = asked(); }
int rows_of<R : IRows>(int more) { return R.rows * COUNT + more; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    int zero = id.x;

    float a[COUNT];
    fill(a, 1);
    float b[COUNT] = a;
    b[0] = 10;
    shared_by_all = doubled(b);
    printf("%f %f %f\n", sum(a), sum(b), sum(shared_by_all));
    printf("%d %d\n", a.getCount(), zeros.getCount());

    const int local = COUNT / 2;
    int of_local[local];
    of_local[local - 1] = 5;
    int by_cast[(int)FEW];
    by_cast[2] = 6;
    int by_small[SMALL];
    by_small[1] = 7;
    int by_choice[COUNT > 3 ? COUNT : 3];
    by_choice[COUNT - 1] = 8;
    int by_table[BOTH[0]];
    by_table[7] = 9;
    printf("%d %d %d %d %d\n", of_local[zero + 1], by_cast[zero + 2], by_small[zero + 1], by_choice[zero + 3], by_table[zero + 7]);

    Track t = make(2);
    Track u = zero == 0 ? t : nothing;
    u.at[1] = 100;
    printf("%f %f %f %f\n", t.last(), t.at[1], u.at[zero + 1], nothing.at[zero + 1]);

    float rows[2][COUNT];
    rows[0] = a;
    rows[1] = b;
    float columns[COUNT][2];
    for (int i = 0; i < COUNT; i++)
    {
        columns[i][0] = i;
        columns[i][1] = 2 * i;
    }
    printf("%f %f %f\n", rows[zero + 1][0], rows[zero][1], columns[COUNT - 1][zero + 1]);

    zeros[zero + 1] += 1;
    printf("%f %f %f\n", zeros[0], zeros[1], zeros[MORE - 1]);

    // Every element gets what its struct says.
    Mark own[COUNT] = {};
    Marks inside = {};
    printf("%f %d %f %d %d %f\n", own[zero + 3].y, own[1].x, marks[zero + 2].y, inside.all[zero + 2].x, inside.number, defaults<3>(zero));
    printf("%d\n", rows_of<Asked>(zero + 1));
}
