// Structs whose values would have no end, and others that only refer to themselves.
struct Alone { float a; Alone[2] b; }

struct First { float a; Second b; }
struct Second { Optional<First> c; }

struct Growing<T> { Growing<Growing<T>> more; }

struct Smooth : IDifferentiable { float a; DifferentialPair<Smooth> b; }

interface IOther { associatedtype Other; }
struct Holder<T : IOther> { T.Other held; }
struct Filled : IOther { typealias Other = Holder<Filled>; Holder<Filled> holder; }

struct Third { Fourth a; }
struct Sixth { Third a; }
struct Fourth { Sixth a; }

struct Linked { float a; Linked *next; }
struct Counted { float a; static Counted zero; }

[Differentiable] float use(Smooth s, First f) { return s.a; }

void main()
{
    Second s;
    Linked l;
    Smooth a;
    fwd_diff(use)(diffPair(a, a), { });
}
