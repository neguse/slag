import shapes;

struct Mine { int a; }
// The module lets others inherit from these two.
struct Wide : Open { int b; }
struct Round : IShape { float area() { return 1; } }

struct Tall : Closed { int b; }
struct Length : float { int b; }
struct Pixels : Texture2D {}
struct Second : IShape, Closed
{
    float area() { return 2; }
}
