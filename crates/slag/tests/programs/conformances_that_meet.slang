// A type can get the same interface in two ways, and then the shortest one counts, whoever asks.

interface IState
{
    associatedtype Record;
    static int id();
}
interface IHit : IState {}

struct Through { int number; }
struct Direct { float number; }

struct Hit {}
extension Hit : IHit
{
    typealias Record = Through;
    static int id() { return 1; }
}
extension Hit : IState
{
    typealias Record = Direct;
    static int id() { return 2; }
}

struct Input<T : IHit>
{
    T.Record record;
    int id() { return T.id(); }
}
int idOfState<T : IState>() { return T.id(); }
int idOfHit<T : IHit>() { return T.id(); }
int idByWay<T : IHit>() { return idOfState<T>(); }

void main()
{
    Input<Hit> input;
    input.record.number = 1.5;
    printf("%f\n", input.record.number);
    printf("%d %d %d %d\n", input.id(), idOfState<Hit>(), idOfHit<Hit>(), idByWay<Hit>());
}
