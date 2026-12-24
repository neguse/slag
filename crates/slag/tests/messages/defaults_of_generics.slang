// What a generic parameter can say about the others.
interface IShape { }
struct Disc : IShape { }
struct Name { }
struct Later<T = U, U = int> { }
struct Own<T = T> { }
struct Number<let N : int = M, let M : int = 3> { }
struct Bound<T : IPair<U>, U> { }
interface IPair<T> { }
struct Wrong<T : IShape = Name> { }
struct Right<T : IShape = Disc, let N : int = sizeof(T)> { }
extension<T = int> Array<T, 2> { }
void draw<T : IShape = Name>() { }
void main()
{
    Later later;
    Wrong wrong;
    Right right;
    Wrong<Disc> given;
    draw();
}
