struct Flags
{
    float half : 4;
    uint wide : 40;
    static int shared : 3;
    const uint fixed : 2;
    uint start : 2 = 1;
}
struct Two { uint a : 4; int b : 4; int c; }
cbuffer Block { uint inside : 4; }
void show(Two t) { t.a = 1; }
void main()
{
    Two t = { 1, 2 };
    Two u = Two(1, 2);
    int local : 3;
}
interface ITwo { int asked : 3; }
extension Two { int added : 4; }
