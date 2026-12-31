// An extension can be about a type whose argument has to fulfil a constraint, which another extension of the same declaration can be what fulfils.
interface IArea { int area(); }
interface ICount { int count(); }
interface ILike<T> { int like(T other); }

struct Unit : IArea { int area() { return 3; } }
struct Twice<T : IArea> : IArea { T inner; int area() { return inner.area() * 2; } }

extension Twice<Twice<Unit>> : ICount { int count() { return 2; } }
extension Twice<Twice<Twice<Unit>>> : ICount { int count() { return 3 + area(); } }
extension Twice<Unit> : ICount { int count() { return 1; } }
extension Twice<Twice<Unit>> : ILike<Twice<Unit>> { int like(Twice<Unit> other) { return area() + other.area(); } }

// The same through names.
typealias Three = Twice<Twice<Twice<Unit>>>;
typealias Four = Twice<Three>;
extension Four { int name() { return 44; } }
extension Four : ICount { int count() { return 4 + name(); } }

// Only an extension makes this one conform.
struct Pair<A : ICount, B : ICount> { A a; B b; }
extension Pair<Twice<Unit>, Twice<Twice<Unit>>> : ICount { int count() { return a.count() * 10 + b.count(); } }

int count<T : ICount>(T value) { return value.count(); }
int like<A, T : ILike<A>>(T value, A other) { return value.like(other); }

void main()
{
    Twice<Unit> one = {};
    Twice<Twice<Unit>> two = {};
    Three three = {};
    Four four = {};
    Pair<Twice<Unit>, Twice<Twice<Unit>>> pair = {};
    printf("%d %d %d %d\n", count(one), count(two), count(three), count(four));
    printf("%d %d\n", count(pair), like<Twice<Unit> >(two, one));
}
