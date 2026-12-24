// Equations between types lead from one to the next, and also through the names of members.

interface IValue { associatedtype X; X get(); }
struct Three : IValue { typealias X = int; int get() { return 3; } }

// The promises about both parameters are about one type.
int take_turns<T, U>(T a, U b)
    where U : IValue
    where T : IValue
    where U.X == int
    where T == U
{
    T other = b;
    T.X x = other.get();
    return x + a.get() * b.get();
}

// What is known about `V` reaches the members of `T.X`, which are named before the equation is.
interface IOuter { associatedtype X : IValue; X inner(); }
struct Outer : IOuter { typealias X = Three; Three inner() { return {}; } }
int through_a_member<T : IOuter, V : IValue>(T a, V b)
    where T.X.X == int
    where V.X == T.X.X
    where T.X == V
{
    V v = a.inner();
    V.X n = v.get();
    return n * 10 + b.get();
}

// An interface that says how two of its types belong together.
interface IShape
{
    associatedtype Dual : IShape;
    __constraint Dual.Dual == This;
    Dual dual();
    int sides();
}
struct Cube : IShape { typealias Dual = Octahedron; Octahedron dual() { return {}; } int sides() { return 6; } }
struct Octahedron : IShape { typealias Dual = Cube; Cube dual() { return {}; } int sides() { return 8; } }
int there_and_back<S : IShape>(S s)
{
    S back = s.dual().dual();
    S again = back.dual().dual().dual().dual();
    return back.sides() * 10 + again.dual().sides();
}

// Such names can go on for ever.
interface IStep
{
    associatedtype Next : IStep;
    associatedtype Value;
    __constraint Next.Value == Value;
    Next next();
    Value value();
}
struct Last : IStep { typealias Next = Last; typealias Value = int; Last next() { return this; } int value() { return 1; } }
struct First : IStep { typealias Next = Last; typealias Value = int; Last next() { return {}; } int value() { return 2; } }
A.Value go_on<A : IStep, B : IStep>(A a, B b)
    where A.Value == B.Next.Next.Value
{
    A.Value v = b.next().next().next().next().value();
    v = a.value();
    return v;
}

// The type is only known by names that go through it.
struct Box<T> : IValue { typealias X = T; T held; T get() { return held; } }
interface IPacked { associatedtype B : IValue; B pack(); }
struct Packed : IPacked { typealias B = Box<int>; int n; Box<int> pack() { return { n }; } }
P.B.X unpack<P : IPacked>(P p) where P.B == Box<P.B.X>
{
    P.B box = p.pack();
    Box<P.B.X> copy = box;
    return copy.held;
}

// The innermost types are equal when the types around them are.
U in_pairs<T : IOuter, U>(T a, U b)
    where Tuple<T.X.X, Box<T.X.X>> == Tuple<U, Box<U>>
{
    U n = a.inner().get();
    return n;
}

void main()
{
    Three three;
    Outer outer;
    Cube cube;
    First first;
    Packed packed = { 9 };
    printf("%d\n", take_turns(three, three));
    printf("%d\n", through_a_member(outer, three));
    printf("%d\n", there_and_back(cube));
    printf("%d\n", go_on(first, first));
    printf("%d\n", unpack(packed));
    printf("%d\n", in_pairs(outer, 4));
}
