// targets: spirv
// A function gives the address of its parameter away. What the program writes there after the call is in the variable.

struct Stack
{
    int items[2];
    int count;

    [mutating] int* push(int item)
    {
        items[count] = item;
        return &items[count++];
    }
}

struct Way
{
    int* to;
}

int* returned(inout int value)
{
    value += 1;
    return &value;
}

void thrown(inout int value) throws int*
{
    value += 1;
    throw &value;
}

void kept(inout int value, out Way way)
{
    value += 1;
    way.to = &value;
}

static int own[2];

RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main()
{
    int numbers[3] = { 1, 2, 3 };
    *returned(numbers[0]) = 10;
    do { try thrown(numbers[1]); } catch (e : int*) { *e = 20; }
    Way way;
    kept(numbers[2], way);
    *way.to = 30;
    for (int i = 0; i < 3; i++)
        result[i] = numbers[i];

    Stack stacks[2];
    stacks[1].count = 0;
    stacks[1].push(5);
    *stacks[1].push(6) += 40;
    result[3] = stacks[1].items[0];
    result[4] = stacks[1].items[1];

    own[1] = 7;
    *returned(own[1]) += 50;
    result[5] = own[1];

    // The function gets the same variable twice.
    int* both = returned(numbers[0]);
    kept(numbers[0], way);
    *both += 1;
    *way.to += 1;
    result[6] = numbers[0];
}
