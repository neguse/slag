// `__target_switch` takes one case while the program is compiled.

int exact()
{
    __target_switch
    {
    case cpp: return 1;
    case cpu_kernel_cpp: return 2;
    case hlsl: return 3;
    default: return 4;
    }
}

int left_over()
{
    __target_switch
    {
    case cpu_host_cpp: return 1;
    case cpp: return 2;
    case spirv: return 3;
    default: return 4;
    }
}

int first_of_equals()
{
    int found = 0;
    __target_switch
    {
    default: found = 1; break;
    case cpp: found = 2;
    case cpp: found = 3;
    }
    return found;
}

int only_default()
{
    __target_switch
    {
    case metal:
    case wgsl: return 1;
    default: return 2;
    }
}

int in_a_loop()
{
    int sum = 0;
    for (int i = 0; i < 6; i++)
    {
        __target_switch
        {
        case hlsl: return 100;
        case cpp:
            if (i == 1) continue;
            if (i == 3) break;
            sum += i;
        }
        sum += 10;
    }
    return sum;
}

interface IShape { int kind(); }
struct Round : IShape { int kind() { __target_switch { case cpp: return 7; default: return 8; } } }
struct Pair<T : IShape, int N>
{
    T item;
    int kinds() { __target_switch { case cpp: { int a[N]; a[N - 1] = item.kind(); return a[N - 1] + N; } default: return 0; } }
}

void main()
{
    printf("%d %d %d %d\n", exact(), left_over(), first_of_equals(), only_default());
    printf("%d\n", in_a_loop());
    Pair<Round, 3> p;
    printf("%d\n", p.kinds());
}
