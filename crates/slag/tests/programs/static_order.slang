// The initial values of 'static' variables can change other variables, so their order can be seen.
// Each one is computed when a reader of 'main' would meet the variable who looks up every name at once.

static int count = 0;
int next()
{
    count = count + 1;
    return count;
}

static int one = next();
static int two = next();
static int three = next();
static int four = next();
// What a value needs comes first.
static int five = next() + 100 * one;

int inner() { return two; }
int outer() { return inner() + 10 * three; }

struct Pair { int a; int b; }
static Pair pair = { next(), next() };
static int list[2] = { next(), next() };
int deep(int n)
{
    if (n > 0)
        return list[0];
    return pair.b;
}
static int needs_both = deep(1) * 1000 + next();

static int in_case = next();
static int after_switch = next();
static int last = next();
int pick(int k)
{
    switch (k)
    {
    case 0:
        return in_case;
    default:
        break;
    }
    if (k > 1 && last > 0)
        return after_switch;
    return k;
}

static int never = next();

void main()
{
    static int inside = next();
    printf("%d\n", outer());
    printf("%d %d %d %d %d\n", four, five, three, two, one);
    printf("%d\n", needs_both);
    printf("%d %d %d %d\n", list[1], list[0], pair.b, pair.a);
    printf("%d %d %d\n", pick(0), pick(1), pick(2));
    printf("%d %d\n", last, inside);
    printf("%d\n", count);
}
