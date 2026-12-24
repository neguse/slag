interface IShape { float area(); }
type_param Whole : IShape;
__generic_value_param Count : int;

float area(Whole shape) { return shape.area() * Count; }
void inside()
{
    type_param Local : IShape;
}
