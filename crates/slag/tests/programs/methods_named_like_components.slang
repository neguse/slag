// An extension can give a number or a short vector a member that is called like a component of a longer vector.
interface IBlue { int b(); }
extension<T : __BuiltinFloatingPointType> T : IBlue { int b() { return 2; } }
extension float { int g() { return 4; } int rgba() { return 5; } }
extension float2 { int a() { return 6; } }
extension half2 { property int z { get { return 7; } } }

void main()
{
    float x = 1.5;
    float2 v = { 2.5, 3.5 };
    half2 h = half2(1, 2);
    // What the type has itself goes before an extension, and components that it has can still be mixed.
    printf("%d %d %d %f\n", x.b(), x.g(), x.rgba(), x.r);
    printf("%d %f %f\n", v.a(), v.gr.x, v.xx.y);
    printf("%d %f\n", h.z, h.y);
}
