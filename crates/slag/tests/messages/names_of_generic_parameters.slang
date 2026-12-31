// Messages about generic declarations name the parameters as the program does.
interface IValue { int value(); }
interface IPart { associatedtype Part : IValue; }
interface IWhole<T> { T whole(); }

// The type that a declaration gives does not fit.
struct First<A> : IPart { typealias Part = A; }
struct Second<A, B> : IPart { typealias Part = First<B>; }
extension<C : IValue> C : IPart { typealias Part = First<C>; }

// What a field, a base or a second declaration says is wrong.
struct Bits<D> { D few : 3; }
struct Base<E> { E e; __init(E e) { this.e = e; } }
struct Derived<F> : Base<F> { F f; }
F twice<F>(F x) { return x; }
F[2] twice<F>(F x) { return { x, x }; }
struct Open<G> { G[] g; }
struct Closed<G> : Open<G> { int n; }
struct Many<H> { StructuredBuffer<Many<H>> inside; }

// The same goes for what a function has in it.
void resource<J>(J x) { Optional<StructuredBuffer<J>> found = none; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main() {}
