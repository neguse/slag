struct Part { int count; int* deep; }
Part part;

// `<` after a member that is a value compares it, unless a name follows, which makes a declaration.
part.deep<0> outside;
int more(int limit, int other) { return part.count < limit > (other); }
void inside()
{
    part.count<uint> inner = 0;
    struct Local { int own; }
    Local local;
    local.own<4> last;
}
