// A module looks at the extensions of a type in the order of its imports, although one of them needs the other one.
import far;
import near;

void main() { printf("%d\n", f1(S0())); }
