// Functions that throw, and what happens to variables and deferred statements on the way out.
enum Err { None, Bad, Worse }
struct Details { int code; float2 at; }
interface IStep { associatedtype E; [mutating] int step(int x) throws E; static int kind() throws E; }
struct Sum : IStep
{
    typealias E = Err;
    int sum;
    [mutating] int step(int x) throws Err { sum += x; if (x == 2) throw Err.Worse; return sum; }
    static int kind() throws Err { return 1; }
}
struct Fixed : IStep
{
    typealias E = Details;
    int by;
    int step(int x) throws Details { return x * by; }
    static int kind() throws Details { if (by_kind == 0) return 100; throw Details(by_kind, float2(1, 2)); }
}
static int by_kind = 0;
int all<T : IStep>(inout T t, int n) throws T.E
{
    int r = try T.kind();
    for (int i = 0; i < n; i++) r += try t.step(i);
    return r;
}
// It keeps the promise of a requirement that may throw without doing so itself.
struct Calm : IStep { typealias E = int; int step(int x) { return x; } static int kind() { return 40; } }
int quiet<T : IStep>(T t, int n)
{
    do { return try all(t, n); } catch { return -1; }
}
int noted(int n) throws Err { defer printf("noted %d\n", n); if (n == 1) throw Err.Bad; return n * 2; }
int coded(int n) throws Details { if (n == 2) throw Details(n, float2(1.5, 0.25)); return n * 3; }
void nothing(int n) throws Err { if (n == 1) throw Err.Bad; printf("nothing %d\n", n); }
int both(int n) throws Err
{
    defer printf("both\n");
    do {
        defer printf("first\n");
        {
            defer printf("inner\n");
            let a = try noted(n);
            let b = try coded(n);
            printf("ok %d %d\n", a, b);
        }
        defer printf("second\n");
        printf("end\n");
    } catch (e : Details) {
        printf("details %d %f\n", e.code, e.at.x);
    }
    return 100 + n;
}
int chain(int n)
{
    do {
        if (n == 0) throw Err.Bad;
        if (n == 1) throw 7;
        return -1;
    } catch (e : Err) {
        printf("handler of Err\n");
        throw 8;
    } catch (e : int) {
        return e;
    }
}
void loops()
{
    for (int i = 0; i < 4; i++) {
        do {
            defer printf("round %d\n", i);
            if (i == 1) continue;
            if (i == 3) break;
            printf("got %d\n", try noted(i - 1));
        } catch (e : Err) {
            printf("not reached\n");
        }
        printf("after %d\n", i);
    }
}
int late(int n)
{
    defer { do { try nothing(n); } catch (e : Err) { printf("late %d\n", (int)e); } }
    printf("early\n");
    return n;
}
// What it wrote before the error stays, except behind a property.
void change(inout int a, out int b, int n) throws int { a += 1; b = 5; if (n > 0) throw n; a += 10; }
struct Box
{
    int2 v;
    property int first { get { return v.x; } set { printf("set %d\n", newValue); v.x = newValue; } }
}
void main()
{
    Sum s = { 0 };
    do { printf("%d\n", try all(s, 4)); } catch (e : Err) { printf("Err %d %d\n", (int)e, s.sum); }
    printf("%d %d\n", quiet(s, 2), quiet(s, 3));
    Fixed f = { 5 };
    printf("%d %d\n", quiet(f, 3), quiet(Calm(), 4));
    by_kind = 9;
    do { printf("%d\n", try all(f, 3)); } catch (e : Details) { printf("%d %f\n", e.code, e.at.y); }
    for (int i = 0; i < 3; i++)
        do { printf("%d\n", try both(i)); } catch (e : Err) { printf("Err %d\n", (int)e); }
    for (int i = 0; i < 3; i++) printf("%d\n", chain(i));
    loops();
    printf("%d %d\n", late(0), late(1));
    for (int i = 0; i < 2; i++) {
        Box box = { int2(3, 4) };
        int q[2] = { 8, 9 };
        do { try change(box.first, box.v.y, i); try change(q[0], q[1], i); } catch (e : int) { printf("int %d\n", e); }
        printf("%d %d %d %d\n", box.v.x, box.v.y, q[0], q[1]);
        do { try change(q[0], q[1], i); } catch (e : int) { }
        printf("%d %d\n", q[0], q[1]);
    }
}
