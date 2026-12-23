// What `sizeof` and its relatives say about types, on their own and as a generic parameter.
enum Small : uint8_t { One }
struct Mixed { bool a; float2 b; bool c; double d; float2x2 m; int8_t e; }
struct Held { int* p; bool b; }
struct Node { int8_t v; Node* next; bool last; }
struct Padded<T> { T t; uint8_t rest[sizeof(T)]; int* p; }
static const int PointerWords = sizeof(int*) / 4 + 1;
struct Counted { Atomic<uint> n; float4 b; }
struct Words<T> { int words[sizeof(T) / 4]; }
// The length in the second field is only known when the types before it are finished.
struct Late { Held first; Words<Counted> second; }

int size<T>() { return sizeof(T); }
int align<T>() { return alignof(T); }
int inside<T>() { T many[sizeof(T)]; return sizeof(many); }
int number<let N : int>() { return N; }
int half<T>() { return number<sizeof(T) / 2>() + (sizeof(T) == 12 ? 100 : 200); }

void main()
{
    int* p = nullptr;
    Mixed mixed = {};
    printf("%d %d %d %d\n", sizeof(p), sizeof(nullptr), alignof(nullptr), sizeof(void));
    printf("%d %d %d %d\n", sizeof(mixed), alignof(Mixed), sizeof(Small), sizeof(bool3));
    printf("%d %d %d %d\n", sizeof(Held), alignof(Held), sizeof(Held[2]), sizeof(Node));
    printf("%d %d %d %d\n", sizeof(Optional<double>), sizeof(Tuple<bool, int*, bool>), sizeof(Atomic<uint64_t>), sizeof(intptr_t));
    printf("%d %d %d %d\n", size<int*>(), size<bool>(), size<Held>(), size<float3>());
    printf("%d %d %d %d\n", align<Mixed>(), align<bool>(), align<Held>(), align<float3>());
    printf("%d %d %d\n", inside<Held>(), half<Held>(), half<int>());
    printf("%d %d %d\n", sizeof(Padded<Held>), sizeof(Padded<int>), PointerWords);

    printf("%d %d %d\n", sizeof(Mixed, ScalarDataLayout), alignof(Mixed, ScalarDataLayout), sizeof(Mixed, DefaultDataLayout));
    printf("%d %d %d\n", sizeof(Mixed, Std430DataLayout), alignof(Mixed, Std430DataLayout), sizeof(Mixed[2], Std430DataLayout));
    printf("%d %d %d\n", sizeof(Mixed, Std140DataLayout), alignof(Mixed, Std140DataLayout), sizeof(float[3], Std140DataLayout));
    printf("%d %d %d\n", sizeof(Mixed, CDataLayout), alignof(Mixed, CDataLayout), sizeof(bool, CDataLayout));

    printf("%d %d %d\n", __naturalStrideOf<Held>(), __naturalStrideOf<float3>(), __naturalStrideOf<bool>());
    printf("%d %d %d %d\n", __naturalAlignmentOf<float3>(), __naturalAlignmentOf<float4>(), __elemToByteOffset<Held>(3), __byteToElemOffset<float2>(24));
    printf("%d %d %d %d\n", __sizeOf<Mixed>(), __alignOf(mixed), __sizeOf(p), __alignOf<int8_t>());

    Late late;
    late.second.words[4] = 7;
    printf("%d %d\n", countof(late.second.words), late.second.words[4]);

    Mixed* at = &mixed;
    printf("%d %d %d\n", __offsetOf(mixed, mixed.c), __offsetOf(mixed, mixed.m), __offsetOf(mixed, mixed.e));
    printf("%d %d %d\n", int(uint64_t(&at->c) - uint64_t(at)), int(uint64_t(&at->m) - uint64_t(at)), int(uint64_t(&at->e) - uint64_t(at)));
}
