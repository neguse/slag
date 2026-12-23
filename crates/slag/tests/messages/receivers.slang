// Who may say how a function gets 'this', and where there is none.

[mutating] void free() { }

struct Counter
{
    static const int count = 2;
    int value;
    [mutating] __init(int start) { value = start; }
    [constref] static void none() { }
    [mutating] [nonmutating] void both() { value = 1; }
    [mutating] [mutating] void twice() { value = 1; }
    int last(int[this.count] list) { return list[this.count - 1]; }
    static int half() { return this.count / 2; }
    static int current() { return this.value; }
    void room(int[this.value] list) { }
    [mutating] property int half { get { return value / 2; } }
}
