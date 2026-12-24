// Words of C and C++ that shaders do not have, or have in another form.
signed int whole;
long distance;
unsigned count;
unsigned char letter;
unsigned short small;
long long large;
struct Sum { int total; }
Sum operator plus(Sum a, Sum b) { return { a.total + b.total }; }
int operator[](Sum s, int i) { return s.total; }
struct Row { int values[4]; __subscript(int i) { get { return values[i]; } } }
enum class { Red, Green }
class Owner { int held; __deinit(int code) { } }
int size(int x) { return (unsigned int)x + sizeof(unsigned char); }
