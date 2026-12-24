// Constants and types that several blocks of a function declare under the same name.

#define LENGTH(N) { static const int Count = N; static const int Twice = Count * 2; struct Row { int a[Count]; }; Row row; total = total * 1000 + Twice + row.a.getCount(); }

int area<let M : int, let K : int, let Turned : bool>()
{
    if (Turned)
    {
        static const int Total = M * K;
        return Total;
    }
    else
    {
        static const int Total = K + M;
        static const int Half = (Total + 1) / 2;
        return Half;
    }
}

int perWord<T>(int i)
{
    switch (sizeof(T))
    {
    case 2: { static const int Each = 4 / sizeof(T); return i / Each; }
    case 4: { static const int Each = 8 / sizeof(T); return i * Each; }
    default: return 0;
    }
}

int nested()
{
    int total = 0;
    {
        static const int Count = 4;
        {
            static const int Count = 5;
            static const int More = Count + 1;
            total += More;
        }
        static const int More = Count + 2;
        total = total * 100 + More;
    }
    return total;
}

int fromMacros()
{
    int total = 0;
    LENGTH(3)
    LENGTH(4)
    return total;
}

void main()
{
    printf("%d %d\n", area<3, 4, true>(), area<3, 4, false>());
    printf("%d %d\n", perWord<half>(6), perWord<float>(6));
    printf("%d\n", nested());
    printf("%d\n", fromMacros());
}
