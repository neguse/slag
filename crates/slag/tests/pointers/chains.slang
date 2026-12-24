// targets: spirv metal
// Pointers to pointers, whose targets are in memory that the host sees.
struct First { int* next; int* list[2]; };
struct Second { int** next; };
struct Third { int*** next; };

uniform int* numbers;
uniform First* first;
uniform Second* second;
uniform Third* third;

void build(First* a, Second* b, Third* c, int* data)
{
    a->next = data;
    a->list[1] = data + 1;
    b->next = __getAddress(a->next);
    c->next = __getAddress(b->next);
}

int follow(Third* c)
{
    int*** x = c->next;
    int** y = *x;
    int* z = *y;
    return *z;
}

int second_of(int** list)
{
    return *list[1];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main()
{
    build(first, second, third, numbers);
    int** list = __getAddress(first->list[0]);
    numbers[0] = follow(third) + second_of(list);
    second->next = list + 1;
}
