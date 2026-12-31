// What the constant of a type follows from can change, so its name stands for a new value wherever it is read.
static int seed = 1;
static float scale = 1;
static int runs = 0;
int count() { runs++; return runs; }

struct Pair { int a; int b; int sum() { return a + b; } }
interface IStep { static const int stride; int get(); }
struct Plain
{
    static const int next = seed + 1;
    static const int twice = next * 2;
    static const int3 three = int3(seed, seed + 1, seed + 2);
    static const int list[3] = { seed, seed * 2, seed * 3 };
    static const Pair pair = { seed, seed + 1 };
    static const int counted = count();
    static const float half = scale / 2;
    // Nobody changes this one, so it keeps what it had at the start.
    static let kept = seed + 1;
    static int free = next;
    int read() { return next; }
}
struct Generic<int N> { static const int more = seed + N; }
extension Pair { static const int added = seed + 100; }
struct Slow : IStep { static const int stride = seed; int get() { return stride; } }
struct Fast : IStep { static const int stride = 7; int get() { return stride; } }

int asked<T : IStep>() { return T.stride * 2; }
int firstTime() { static int kept = Plain.next + int(Plain.half); return kept; }
int fromStart = Plain.next;
[Differentiable]
float scaled(float x) { return x * Plain.half; }

void main()
{
    printf("%d %d %d\n", Plain.free, Plain.kept, runs);
    seed = 10;
    printf("%d %d %d %d\n", Plain.next, Plain.twice, Plain.free, Plain.kept);
    printf("%d %d %d\n", Generic<3>.more, Pair.added, firstTime());
    seed = 20;
    Plain plain;
    printf("%d %d %d\n", plain.next, plain.read(), Plain.twice);
    int at = seed / 10;
    printf("%d %d %d %d\n", Plain.three.y, Plain.three[at], Plain.list[1], Plain.list[at]);
    printf("%d %d\n", Plain.pair.b, Plain.pair.sum());
    printf("%d %d %d\n", Generic<3>.more, Generic<4>.more, firstTime());
    printf("%d %d %d\n", asked<Slow>(), asked<Fast>(), Slow.stride);
    IStep some = Slow();
    seed = 30;
    printf("%d\n", some.get());
    int first = Plain.counted;
    int second = Plain.counted;
    printf("%d %d %d\n", first, second, runs);
    seed = 0;
    int rounds = 0;
    while (Plain.next < 5) { seed++; rounds++; }
    printf("%d %d\n", rounds, seed);
    scale = 8;
    DifferentialPair<float> way = fwd_diff(scaled)(diffPair(3.0, 1.0));
    scale = 20;
    DifferentialPair<float> back = diffPair(3.0);
    bwd_diff(scaled)(back, 1.0);
    printf("%d %d %d\n", int(way.p), int(way.d), int(back.d));
}
