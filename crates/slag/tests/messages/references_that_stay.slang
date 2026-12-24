class Node
{
    int value;
    void become(Node other)
    {
        this = other;
    }
}
struct Counter
{
    int count;
    void add()
    {
        count += 1;
    }
}
