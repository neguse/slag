// What a public interface asks for can be used through every type that has it.
import library;

int use(Shape s) {
    Shape.Scalar x = 1;
    Shape.Own y = 2;
    return s.size + s.area() + int(x) + y;
}
