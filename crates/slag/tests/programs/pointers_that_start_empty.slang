// A pointer that is null from the beginning still has the members of what it would point to.
// The program asks before it uses one, so each line below says that there was nothing.
struct Meter
{
    float kept;
    float marks[2];
    property float shown { get { return kept * 2; } set { kept = newValue / 2; } }
    property float noted { get { return kept; } ref { return kept; } }
    __subscript(int i) -> float { get { return marks[i]; } set { marks[i] = newValue; } }
}

struct Holder<T>
{
    T held;
    property T inside { get { return held; } set { held = newValue; } }
}

void raise(inout float x) { x += 1; }

float readOr(Meter* m, float other) { return m ? m.shown : other; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Meter* none = {};
    Meter* never = nullptr;
    let same = (Meter*)nullptr;
    Holder<float3>* empty = {};
    if (none)
    {
        none.shown = 5;
        none.shown += 1;
        none->shown *= 2;
        raise(none.shown);
        printf("%f\n", none.shown);
    }
    if (never)
    {
        (*never)[1] = 3;
        (*never)[1] += 3;
        raise((*never)[0]);
        printf("%f\n", (*never)[1] + never.noted);
    }
    if (same)
    {
        same.noted += 2;
        printf("%f\n", same.noted);
    }
    if (empty)
    {
        empty.inside.y = 4;
        printf("%f\n", empty.inside.z);
    }
    printf("%d %d %d %d\n", none == nullptr, never == nullptr, same == nullptr, empty == nullptr);

    Meter real = { 1.5, { 7, 8 } };
    Meter* some = &real;
    some.shown += 1;
    raise((*some)[1]);
    printf("%f %f %f\n", some.shown, (*some)[1], real.kept);
    printf("%f %f\n", readOr(some, 9), readOr({}, 9));
}
