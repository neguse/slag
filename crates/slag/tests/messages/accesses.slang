struct Roots { int* p; }
ConstantBuffer<Roots> roots;

void move<let bytes : int>(int* p)
{
    storeAligned<bytes>(p, loadAligned<bytes * 2>(p));
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    move<4>(roots.p);
    move<3>(roots.p);
    int x = loadAligned<0>(roots.p);
    x += loadAligned<-4>(roots.p);
    void* any = (void*)roots.p + 1;
}
