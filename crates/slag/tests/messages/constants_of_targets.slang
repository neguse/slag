// Constants that are needed while the program is checked, although each target decides their value.
struct List<let N : int> { int all[N]; }
static const int WRONG = 1 / 0;
enum Mask { Top = 1 << 32 }
void main(int x)
{
    switch (x) { case 1 << 35: break; case 1 / 0: break; }
    List<(1 << 36)> all;
    int length[WRONG + 1];
    int other[2 / 0];
}
