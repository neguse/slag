// Pointers that bring the place for a derivative with them.
groupshared float data[4];
groupshared float grad[4];
groupshared float more[4];
groupshared float mgrad[4];
struct Buf : IDifferentiablePtrType { typealias Differential = Buf; int which; int offset;
  float get(int i)
  {
    switch (which) {
        case 0: return data[offset + i];
        case 1: return grad[offset + i];
        case 2: return more[offset + i];
        default: return mgrad[offset + i];
    }
  }
  void add(int i, float v) {
      switch (which) {
          case 1: grad[offset + i] += v;
          break;
          case 3: mgrad[offset + i] += v;
          break;
          default: break;
      }
  }
}
[BackwardDerivative(load_bwd)] [ForwardDerivative(load_fwd)] float load(Buf b, int i) {
    return b.get(i);
}
void load_bwd(DifferentialPtrPair<Buf> b, int i, float d) { b.d.add(i, d); }
DifferentialPair<float> load_fwd(DifferentialPtrPair<Buf> b, int i) {
    return diffPair(b.p.get(i), b.d.get(i));
}
// Its body hides where the derivative of the new pointer is.
[Differentiable] [ForwardDerivative(moved_fwd)] Buf moved(Buf b, int by) { Buf r = { int(b.which), b.offset + by }; return r; }
DifferentialPtrPair<Buf> moved_fwd(DifferentialPtrPair<Buf> b, int by) {
    return DifferentialPtrPair<Buf>(moved(b.p, by), moved(b.d, by));
}
[Differentiable] float behind(Buf b, float x) { return load(moved(b, 2), 1) * x; }
[Differentiable] float two(Buf b, int i) { return load(b, i) * load(b, i + 1); }
[Differentiable] float many(Buf b[2], float x) {
    float s = 0;
    for (int i = 0; i < 2; i++) s += two(b[i], i) * x;
    return s;
}
[Differentiable] float chosen(Buf a, Buf b, float x) {
    Buf c = a;
    if (x > 1) c = b;
    return load(c, 1) * x;
}
void main()
{
    for (int i = 0; i < 4; i++) { data[i] = i + 1; more[i] = i + 5; grad[i] = 0; mgrad[i] = 0; }
    Buf a = { 0, 0 }, da = { 1, 0 }, b = { 2, 1 }, db = { 3, 1 };
    let pa = DifferentialPtrPair<Buf>(a, da); let pb = DifferentialPtrPair<Buf>(b, db);
    bwd_diff(two)(pa, 1, 1.0); printf("%f %f %f %f\n", grad[0], grad[1], grad[2], grad[3]);
    var x = diffPair(2.0);
    x = diffPair(2.0); bwd_diff(chosen)(pa, pb, x, 1.0); printf("%f %f\n", mgrad[2], x.d);
    Buf both[2] = { a, b }; Buf dboth[2] = { da, db }; x = diffPair(2.0);
    bwd_diff(many)(DifferentialPtrPair<Buf[2]>(both, dboth), x, 1.0);
    printf("%f %f %f %f\n", grad[0], grad[1], grad[2], grad[3]);
    printf("%f %f %f %f %f\n", mgrad[0], mgrad[1], mgrad[2], mgrad[3], x.d);
    x = diffPair(2.0); bwd_diff(behind)(pa, x, 1.0); printf("%f %f\n", grad[3], x.d);
}
