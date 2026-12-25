// What functions compute before the program starts is the same as what they compute while it runs.

struct Pile
{
    int count;
    int4 sizes;
    int all[4];
    int2x2 turn;

    __init(int first)
    {
        count = 1;
        sizes = int4(first, 0, 0, 0);
        for (int i = 0; i < 4; i++)
            all[i] = first * i;
        turn = int2x2(1, 2, 3, 4);
    }
    [mutating] void add(int size)
    {
        if (count == 4)
            return;
        sizes[count] = size;
        all[count] += size;
        turn[count & 1].yx = turn[count & 1].xy + size;
        count++;
    }
    int height()
    {
        int sum = 0;
        for (int i = 0; ; i++)
        {
            if (i == count)
                break;
            if (sizes[i] < 0)
                continue;
            sum += sizes[i];
        }
        return sum;
    }
}

int name(int kind)
{
    int found = 0;
    switch (kind)
    {
    case 0:
        found = 10;
        break;
    case 1:
        found = 1;
    case 2:
        found += 2;
        break;
    case 7:
        return -7;
    default:
        found = 99;
    }
    return found * 2;
}

void change(inout int a, out int b, int by)
{
    b = a;
    do
    {
        a -= by;
    } while (a > by);
}

Pile[2] build()
{
    Pile piles[2] = { Pile(3), Pile(-2) };
    for (int k = 0; k < 6; k++)
        piles[k / 4].add(k * k);
    piles[1].sizes.zx = piles[0].sizes.xw;
    int rest;
    change(piles[0].all[2], rest, 4);
    piles[1].all[3] = rest;
    return piles;
}

static const int factor = 3;
static Pile known[2] = build();
static int names[5] = { name(0), name(1), name(2), name(7), name(factor) };

void show(Pile p)
{
    printf("%d of %d: %d %d %d %d\n", p.count, p.height(), p.sizes.x, p.sizes.y, p.sizes.z, p.sizes.w);
    printf("%d %d %d %d, %d %d %d %d\n", p.all[0], p.all[1], p.all[2], p.all[3], p.turn[0][0], p.turn[0][1], p.turn[1][0], p.turn[1][1]);
}

void main()
{
    show(known[0]);
    show(known[1]);
    Pile now[2] = build();
    show(now[0]);
    show(now[1]);
    printf("%d %d %d %d %d\n", names[0], names[1], names[2], names[3], names[4]);
    printf("%d %d %d %d %d\n", name(0), name(1), name(2), name(7), name(factor));
}
