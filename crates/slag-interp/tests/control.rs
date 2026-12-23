//! Threads that part, meet again and leave constructs at different times.

mod common;
use common::*;
use slag_interp::*;
use slag_ir::Mono;

/// Runs a function from the thread number to a number, for each of `n` threads in groups of 8.
fn each_thread(functions: &str, n: u32) -> Vec<u32> {
    let ir = format!(
        "param @out: structured<uint, rw, c> in handle
{functions}
fn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {{
  %1 = swizzle.x %0 : uint
  %2 = call f(%1) : uint
  %3 = load @out : structured<uint, rw, c>
  %4 = buf_ptr %3, %1 : ptr<storage, uint>
  store %4, %2
  return
}}
entry compute \"main\" main threads 8 1 1"
    );
    let out = run(&ir, [n / 8, 1, 1], &[("out", room(n as usize))]);
    assert!(out.report.events.is_empty(), "{:?}", out.report.events);
    out.words("out")
}

/// Compares a shader with the same function in Rust.
fn compare(functions: &str, n: u32, f: impl Fn(u32) -> u32) {
    let expected: Vec<u32> = (0..n).map(f).collect();
    assert_eq!(each_thread(functions, n), expected);
}

#[test]
fn both_sides_of_an_if_give_a_result() {
    compare(
        "fn f(%0: uint) -> uint {
  %1 = bitand %0, uint(1) : uint
  %2 = eq %1, uint(0) : bool
  %3, %4 = if^2 %2 : uint, uint {
    %5 = mul %0, uint(10) : uint
    break^2 %5, uint(1)
  } else {
    break^2 %0, uint(2)
  }
  %6 = mul %4, uint(1000) : uint
  %7 = add %3, %6 : uint
  return %7
}",
        16,
        |i| if i % 2 == 0 { i * 10 + 1000 } else { i + 2000 },
    );
}

#[test]
fn a_block_can_be_left_from_deep_inside() {
    compare(
        "fn f(%0: uint) -> uint {
  %1 = block^0 : uint {
    %2 = lt %0, uint(3) : bool
    if^2 %2 {
      %3 = eq %0, uint(1) : bool
      if^4 %3 {
        break^0 uint(100)
      } else {
        break^4
      }
      break^2
    } else {
      %4 = gt %0, uint(5) : bool
      if^9 %4 {
        return uint(77)
      } else {
        break^0 uint(200)
      }
      unreachable
    }
    %5 = add %0, uint(50) : uint
    break^0 %5
  }
  %6 = add %1, uint(1) : uint
  return %6
}",
        8,
        |i| match i {
            1 => 101,
            0 | 2 => i + 51,
            3..=5 => 201,
            _ => 77,
        },
    );
}

#[test]
fn threads_leave_nested_loops_at_different_times() {
    // The outer loop continues early, the inner one ends in two ways, and some threads return from the middle.
    let shader = "fn f(%0/n: uint) -> uint {
  %1/total = loop^0 (%2/i: uint = uint(0), %3/acc: uint = uint(0)) : uint {
    %4 = lt %2, %0 : bool
    if^2 %4 {
      break^2
    } else {
      break^0 %3
    }
    %5 = rem %2, uint(5) : uint
    %6 = eq %5, uint(3) : bool
    if^7 %6 {
      %7 = add %3, uint(1000) : uint
      continue^0 %7
    } else {
      break^7
    }
    %8/inner = loop^12 (%9/j: uint = uint(0), %10/sum: uint = %3) : uint {
      %11 = mul %2, %9 : uint
      %12 = add %10, %11 : uint
      %13 = add %2, %9 : uint
      %14 = rem %13, uint(7) : uint
      %15 = rem %0, uint(7) : uint
      %16 = eq %14, %15 : bool
      if^19 %16 {
        break^12 %12
      } else {
        break^19
      }
      %17 = gt %12, uint(1500) : bool
      if^23 %17 {
        %18 = add %12, uint(100000) : uint
        return %18
      } else {
        break^23
      }
      %19 = add %12, uint(1) : uint
      continue^12 %19
    } step (%20: uint) {
      %21 = add %9, uint(1) : uint
      %22 = eq %21, uint(6) : bool
      if^31 %22 {
        break^12 %20
      } else {
        break^31
      }
      next^12 %21, %20
    }
    continue^0 %8
  } step (%23: uint) {
    %24 = add %2, uint(1) : uint
    next^0 %24, %23
  }
  return %1
}";
    let same = |n: u32| {
        let mut acc = 0;
        for i in 0..n {
            if i % 5 == 3 {
                acc += 1000;
                continue;
            }
            let mut j = 0;
            loop {
                acc += i * j;
                if (i + j) % 7 == n % 7 {
                    break;
                }
                if acc > 1500 {
                    return acc + 100000;
                }
                acc += 1;
                j += 1;
                if j == 6 {
                    break;
                }
            }
        }
        acc
    };
    compare(shader, 64, same);
    let results: Vec<u32> = (0..64).map(same).collect();
    assert!(results.iter().any(|&r| r > 100000) && results.iter().any(|&r| r < 1500));
}

#[test]
fn a_loop_passes_its_parameters_in_another_order() {
    compare(
        "fn f(%0/n: uint) -> uint {
  %1, %2 = loop^0 (%3/a: uint = uint(0), %4/b: uint = uint(1), %5/i: uint = uint(0)) : uint, uint {
    %6 = eq %5, %0 : bool
    if^2 %6 {
      break^0 %3, %4
    } else {
      continue^0
    }
    unreachable
  } step () {
    %7 = add %3, %4 : uint
    %8 = add %5, uint(1) : uint
    next^0 %4, %7, %8
  }
  %9 = mul %2, uint(1000) : uint
  %10 = add %1, %9 : uint
  return %10
}",
        16,
        |n| {
            let (mut a, mut b) = (0, 1);
            for _ in 0..n {
                (a, b) = (b, a + b);
            }
            a + b * 1000
        },
    );
}

#[test]
fn cases_fall_through_and_meet_again() {
    compare(
        "fn f(%0: uint) -> uint {
  %1 = var : ptr<local, uint>
  store %1, uint(0)
  %2 = switch^2 %0 : uint {
    case uint(1), uint(2) {
      store %1, uint(10)
      %3 = eq %0, uint(2) : bool
      if^5 %3 {
        break^2 uint(1)
      } else {
        break^5
      }
      fallthrough
    }
    case default {
      %4 = load %1 : uint
      %5 = add %4, uint(5) : uint
      store %1, %5
      fallthrough
    }
    case uint(6) {
      %6 = load %1 : uint
      %7 = mul %6, uint(3) : uint
      store %1, %7
      break^2 uint(2)
    }
    case uint(7) {
      return uint(999)
    }
  }
  %8 = load %1 : uint
  %9 = mul %2, uint(100) : uint
  %10 = add %8, %9 : uint
  return %10
}",
        8,
        |i| match i {
            1 => 245,
            2 => 110,
            6 => 200,
            7 => 999,
            _ => 215,
        },
    );
}

#[test]
fn a_switch_works_on_other_integers() {
    compare(
        "fn f(%0: uint) -> uint {
  %1 = cast %0 : int8_t
  %2 = sub %1, int8_t(4) : int8_t
  %3 = switch^2 %2 : uint {
    case int8_t(-4), int8_t(3) {
      break^2 uint(1)
    }
    case int8_t(-1) {
      break^2 uint(2)
    }
    case default {
      break^2 uint(3)
    }
  }
  return %3
}",
        8,
        |i| match i {
            0 | 7 => 1,
            3 => 2,
            _ => 3,
        },
    );
}

#[test]
fn loops_continue_and_break_out_of_a_switch() {
    compare(
        "fn f(%0/n: uint) -> uint {
  %1 = loop^0 (%2/i: uint = uint(0), %3/acc: uint = uint(0)) : uint {
    %4 = add %2, %0 : uint
    %5 = rem %4, uint(4) : uint
    %6 = switch^3 %5 : uint {
      case uint(0) {
        %7 = add %3, uint(1) : uint
        continue^0 %7
      }
      case uint(1) {
        break^3 uint(10)
      }
      case uint(2) {
        %8 = gt %3, uint(40) : bool
        if^8 %8 {
          break^0 %3
        } else {
          break^3 uint(7)
        }
        unreachable
      }
      case default {
        break^3 %2
      }
    }
    %9 = add %3, %6 : uint
    continue^0 %9
  } step (%10: uint) {
    %11 = add %2, uint(1) : uint
    next^0 %11, %10
  }
  return %1
}",
        16,
        |n| {
            let (mut i, mut acc) = (0, 0);
            loop {
                match (i + n) % 4 {
                    0 => acc += 1,
                    1 => acc += 10,
                    2 if acc > 40 => return acc,
                    2 => acc += 7,
                    _ => acc += i,
                }
                i += 1;
            }
        },
    );
}

#[test]
fn calls_in_parted_regions_keep_the_other_threads_out() {
    compare(
        "static @calls: uint in private = uint(0)
fn half(%0/x: uint, %1/steps: inout ptr<local, uint>) -> uint {
  %2 = load @calls : uint
  %3 = add %2, uint(1) : uint
  store @calls, %3
  %4 = bitand %0, uint(1) : uint
  %5 = ne %4, uint(0) : bool
  if^6 %5 {
    %6 = mul %0, uint(3) : uint
    %7 = add %6, uint(1) : uint
    return %7
  } else {
    break^6
  }
  %8 = load %1 : uint
  %9 = add %8, uint(100) : uint
  store %1, %9
  %10 = shr %0, uint(1) : uint
  return %10
}
fn f(%0: uint) -> uint {
  %1 = var \"steps\" : ptr<local, uint>
  store %1, uint(0)
  %2 = add %0, uint(1) : uint
  %3 = loop^3 (%4/x: uint = %2) : uint {
    %5 = gt %4, uint(1) : bool
    %6 = if^5 %5 : uint {
      %7 = call half(%4, %1) : uint
      break^5 %7
    } else {
      break^3 %4
    }
    continue^3 %6
  } step (%8: uint) {
    next^3 %8
  }
  %9 = load %1 : uint
  %10 = load @calls : uint
  %11 = mul %9, uint(100) : uint
  %12 = add %11, %10 : uint
  return %12
}",
        64,
        |i| {
            let (mut x, mut halves, mut calls) = (i + 1, 0, 0);
            while x > 1 {
                calls += 1;
                if x % 2 == 1 {
                    x = 3 * x + 1;
                } else {
                    halves += 100;
                    x /= 2;
                }
            }
            halves * 100 + calls
        },
    );
}

#[test]
fn threads_wait_for_each_other_at_barriers() {
    // Each thread writes its number, then after a barrier adds the numbers of all threads up to its own.
    let ir = "param @out: structured<uint, rw, c> in handle
shared @values: uint[16] in shared
shared @total: uint in shared
fn main(%0/index: uint sys(SV_GroupIndex 0), %1/group: uint3 sys(SV_GroupID 0)) -> void {
  %2 = eq %0, uint(0) : bool
  if^1 %2 {
    store @total, uint(0)
    break^1
  } else {
    break^1
  }
  %3 = elem_ptr @values, %0 : ptr<shared, uint>
  %4 = swizzle.x %1 : uint
  %5 = mul %4, uint(100) : uint
  %6 = add %0, %5 : uint
  store %3, %6
  barrier.sync.shared
  %7 = loop^10 (%8/i: uint = uint(0), %9/sum: uint = uint(0)) : uint {
    %10 = le %8, %0 : bool
    if^12 %10 {
      break^12
    } else {
      break^10 %9
    }
    %11 = elem_ptr @values, %8 : ptr<shared, uint>
    %12 = load %11 : uint
    %13 = add %9, %12 : uint
    continue^10 %13
  } step (%14: uint) {
    %15 = add %8, uint(1) : uint
    next^10 %15, %14
  }
  %16 = atomic.add.workgroup @total, %7 : uint
  barrier.sync.shared
  %17 = load @total : uint
  %18 = load @out : structured<uint, rw, c>
  %19 = mul %4, uint(16) : uint
  %20 = add %19, %0 : uint
  %21 = buf_ptr %18, %20 : ptr<storage, uint>
  %22 = add %7, %17 : uint
  store %21, %22
  return
}
entry compute \"main\" main threads 4 2 2";
    let out = run(ir, [3, 1, 1], &[("out", room(48))]);
    let expected: Vec<u32> = (0..3)
        .flat_map(|g| {
            let sum = move |k: u32| (0..=k).map(|i| i + g * 100).sum::<u32>();
            let total: u32 = (0..16).map(sum).sum();
            (0..16).map(move |k| sum(k) + total)
        })
        .collect();
    assert_eq!(out.words("out"), expected);
    assert!(out.report.events.is_empty());
}

#[test]
fn an_order_that_matters_shows() {
    // Without a barrier every thread reads what its neighbour may not have written yet.
    let ir = "param @out: structured<uint, rw, c> in handle
shared @values: uint[8] in shared
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = load @out : structured<uint, rw, c>
  %2 = elem_ptr @values, %0 : ptr<shared, uint>
  store %2, %0
  %3 = add %0, uint(4) : uint
  %4 = rem %3, uint(8) : uint
  %5 = elem_ptr @values, %4 : ptr<shared, uint>
  %6 = load %5 : uint
  %7 = buf_ptr %1, %0 : ptr<storage, uint>
  store %7, %6
  return
}
entry compute \"main\" main threads 8 1 1";
    let results = ORDERS.map(|order| {
        let options = Options {
            order,
            wave: 4,
            ..Options::default()
        };
        let out = run_as::<Mono>(ir, [1; 3], &[("out", room(8))], &options).unwrap();
        (out.words("out"), out.report.times(Event::Undefined))
    });
    let garbage = 0xcdcd_cdcd;
    assert_eq!(results[0], (vec![4, 5, 6, 7, 0, 1, 2, 3], 0));
    assert_eq!(
        results[2],
        (vec![garbage, garbage, garbage, garbage, 0, 1, 2, 3], 4)
    );
    assert_eq!(
        results[3],
        (vec![4, 5, 6, 7, garbage, garbage, garbage, garbage], 4)
    );
}

#[test]
fn a_barrier_that_some_threads_miss_is_reported() {
    let ir = "param @out: structured<uint, rw, c> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = lt %0, uint(3) : bool
  if^1 %1 {
    barrier.sync.shared
    break^1
  } else {
    break^1
  }
  return
}
entry compute \"main\" main threads 8 1 1";
    for order in ORDERS {
        let options = Options {
            order,
            wave: 4,
            ..Options::default()
        };
        let out = run_as::<Mono>(ir, [1; 3], &[("out", room(1))], &options).unwrap();
        assert!(out.report.times(Event::SplitBarrier) > 0);
    }
}

#[test]
fn endless_loops_and_deep_calls_end_with_an_error() {
    let endless = "fn main() -> void {
  loop^0 () {
    continue^0
  } step () {
    next^0
  }
  return
}
entry compute \"main\" main threads 1 1 1";
    let stopped = run_as::<Mono>(endless, [1; 3], &[], &Options::default());
    assert_eq!(stopped.err(), Some(Fault::Stop(slag_base::Stop::Limit)));
    let deep = "fn main() -> void {
  call main()
  return
}
entry compute \"main\" main threads 1 1 1";
    match run_as::<Mono>(deep, [1; 3], &[], &Options::default()).err() {
        Some(Fault::Diag(d)) => assert_eq!(d[0].code, slag_base::Code::own(300)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn reaching_the_unreachable_is_reported() {
    let ir = "param @out: structured<uint, rw, c> in handle
fn main() -> void {
  unreachable
}
entry compute \"main\" main threads 2 1 1";
    let out = run(ir, [1; 3], &[("out", room(1))]);
    assert_eq!(out.report.times(Event::Unreachable), 1);
}

/// The clock goes on with the work, so two runs see the same time.
#[test]
fn threads_know_their_groups_and_the_time() {
    let ir = "param @out: structured<uint, rw, c> in handle
fn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {
  %1 = clock.device : uint2
  %2 = system_value.group_count : uint3
  %3 = system_value.group_size : uint3
  %4 = mul %2, %3 : uint3
  %5 = swizzle.x %4 : uint
  %6 = swizzle.y %4 : uint
  interlock.begin
  debug_break
  interlock.end
  %7 = clock.subgroup : uint64_t
  %8 = cast %7 : uint
  %9 = swizzle.x %1 : uint
  %10 = lt %9, %8 : bool
  %11 = select %10, uint(1), uint(0) : uint
  %12 = make %5, %6, %11, %8 : uint4
  %13 = swizzle.x %0 : uint
  %14 = load @out : structured<uint, rw, c>
  %15 = elem %12, %13 : uint
  %16 = buf_ptr %14, %13 : ptr<storage, uint>
  store %16, %15
  return
}
entry compute \"main\" main threads 2 1 1";
    let once = run(ir, [2, 3, 1], &[("out", room(4))]).words("out");
    assert_eq!(once[..3], [4, 3, 1]);
    assert_eq!(run(ir, [2, 3, 1], &[("out", room(4))]).words("out"), once);
}

/// The last wave of a group can have fewer threads than the others.
#[test]
fn threads_know_their_wave_in_the_group() {
    let ir = "param @out: structured<uint, rw, c> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = system_value.SV_WaveIndex : uint
  %2 = system_value.wave_count : uint
  %3 = mul %2, uint(10) : uint
  %4 = add %3, %1 : uint
  %5 = load @out : structured<uint, rw, c>
  %6 = buf_ptr %5, %0 : ptr<storage, uint>
  store %6, %4
  return
}
entry compute \"main\" main threads 3 2 1";
    let found = run(ir, [1; 3], &[("out", room(6))]).words("out");
    assert_eq!(found, [20, 20, 20, 20, 21, 21]);
}

#[test]
fn a_program_that_ends_itself_stops_the_run() {
    let ir = |limit: u32| {
        format!(
            "fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {{
  %1 = gt %0, uint({limit}) : bool
  if^1 %1 {{
    abort \"too far: %u\", %0
    break^1
  }} else {{
    break^1
  }}
  return
}}
entry compute \"main\" main threads 4 1 1"
        )
    };
    let stop = |limit: u32| {
        let mut names = slag_base::Names::new();
        let module = slag_ir::parse_ok::<Mono>(&ir(limit), &mut names);
        let program = Program::new(&module, &names).unwrap();
        let entry = program.entry("main").unwrap();
        let mut meter = slag_base::Meter::unlimited();
        let (mut host, options) = (Host::default(), Options::default());
        dispatch(&program, entry, [1; 3], &mut host, &options, &mut meter)
    };
    assert!(stop(3).is_ok());
    let Err(Fault::Diag(why)) = stop(2) else {
        panic!("the program goes on");
    };
    assert!(why[0].message.contains("abort()"), "{}", why[0].message);
}
