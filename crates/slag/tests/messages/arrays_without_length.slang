// An array can forget its length where a function takes it, and nowhere else.
struct Textures { Texture2D all[]; }
struct Numbers { float all[]; float at(int i) { return all[i]; } }
interface ISet {}
extension Textures : ISet {}
void use<T : ISet>(T set) {}

Texture2D few[4];

Texture2D[] give() { return few; }
void write(out Texture2D to[]) { to = few; }
void pass(Texture2D from[])
{
    use(Textures(from));
    use(Textures(few));
    use<Textures>({ few });
}
void fixed(Texture2D four[4]) {}
void fix(Texture2D any[]) { fixed(any); }
