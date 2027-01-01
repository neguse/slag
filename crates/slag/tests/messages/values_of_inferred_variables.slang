// Where the value also says the type, upstream does not ask whether the variable can have one.
groupshared let shared = 1;
groupshared var counter = 2;
groupshared int refused = 3;
[vk::push_constant] let pushed = 1.5;
[vk::push_constant] let typed : float = 1.5;
[vk::push_constant] static let own = 1.5;
[vk::constant_id(3)] static var other = 1.5;
[vk::constant_id(4)] static let typedToo : float = 1.5;
[vk::constant_id(5)] __global float global = 1.5;

// To upstream 'row_major' belongs to the type only where the type follows it.
row_major var number : float;
row_major float numberToo;
unorm row_major float2x3 matrix;
