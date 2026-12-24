struct Box<T>
{
    T value;
}
extension<T : IDifferentiable> Box<T> : IDifferentiable { }
