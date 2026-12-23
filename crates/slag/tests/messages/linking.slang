import wanted;
import first;
import second;

int use<T : INamed>(T t) { return t.name() + t.id(); }

[shader("compute")]
[numthreads(missing, 1, 1)]
void main()
{
    int x = missingFunction(1) + noBody(2);
    MissingType t = {};
    x += use(t);
    x += number + function(1) + late;
    Fields f = {};
    Promise p = {};
    x += use(p) + f.a;
    x += twice + twiceFunction(1);
    int cells[twice];
    printf("%d %d", x, cells[2]);
}
