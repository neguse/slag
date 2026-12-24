struct Number { int value; }
interface IKind { int kind(); }
interface ICounts : Number { }
enum Color : Number { Red }
enum Shape : IKind, int { Round }
struct Outer<T> { enum Inner : T { Red }; }
extension Shape : IKind { int kind() { return 1; } }
