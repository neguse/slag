interface IShape { float area(); float scaled(float by) { return area() * by; } static int corners(); associatedtype Unit : IArithmetic; }
struct Square : IShape { float side; float area() { return side * side; } }
struct Disc : IShape
{
    typealias Unit = IShape;
    float r;
    int area(int digits) { return 3; }
    float scaled(float by) { return by; }
    int corners() { return 0; }
    override float round() { return r; }
}
struct Base { int x; }
struct Derived : Base { int y; }
enum Kind : float { A, B }
extension Square : Base { }
void use<T : IShape>(T t) { }
void main()
{
    Base b;
    use(b);
    use<int>(1);
    Square s = { 1 };
    s.perimeter();
}
