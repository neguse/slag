//! Runs whole programs and compares what they print with what upstream makes them print.

use std::path::Path;

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs")
}

/// The files of a program. The ending of the first one says the language.
fn sources(name: &str) -> Vec<(String, String)> {
    let main = folder().join(name);
    let other = ["hlsl", "glsl"].map(|e| main.with_extension(e));
    let other = other.into_iter().find(|p| p.exists());
    crate::common::sources(&other.unwrap_or(main.with_extension("slang")))
}

fn request(main: &str) -> slag::Request {
    slag::Request {
        complete: true,
        experimental: true,
        ..crate::common::request_to_run(main)
    }
}

fn check(name: &str) {
    let sources = sources(name);
    let answer = crate::common::session(&sources).compile(&request(&sources[0].0));
    let expected = std::fs::read_to_string(folder().join(name).with_extension("txt")).unwrap();
    assert_eq!(crate::common::run(&answer), expected);
}

macro_rules! programs {
    ($($name:ident)*) => {
        $(
            #[test]
            fn $name() {
                check(stringify!($name));
            }
        )*
        const ALL: &[&str] = &[$(stringify!($name)),*];
    };
}

programs! { accessors_by_use address_numbers answers_about_types arrays asked_types atomics bitfields bits bits_of_wide_numbers blocks_and_lists borrowed_indices calls casts_as_places casts_through_another_type casts_to_arrays casts_to_many_numbers casts_with_a_step_between choices choices_of_pointers choices_of_vectors claims_beside_packs claims_between_modules claims_in_code claims_in_order_of_code claims_in_order_of_imports claims_in_turn claims_in_values claims_made_twice claims_of_modules claims_of_one_interface claims_that_count claims_through_claims classes classes_generic classes_made commas_behind_assignments comparisons_with_lists components_of_void conformances_that_meet constant_parameters constants_computed constants_in_blocks constants_of_types constraints constraints_in_any_order constraints_in_order constraints_that_change_a_type constructors_beside_fields control converted_members coop_vectors coop_vectors_gradients coop_vectors_in_memory counts_in_assertions dead_assertions default_arguments_run_once default_values defaults_with_this derivatives_of_extended_types derivatives_of_unset_variables derivatives_of_whole_numbers dialect divisions_that_never_run dynamic_objects enums equal_types errors errors_dynamic extensions extensions_about_bigger_types extensions_by_value extensions_in_any_order extensions_of_all_types extensions_of_types_in_types extensions_that_ask_without_an_end fields_that_need_a_value first_values from_zero functions functions_as_values functions_by_default generic_extrema generic_members generics glsl_language glsl_operators gradients_atomics gradients_custom gradients_dynamic gradients_for_all_arguments gradients_forward gradients_generic gradients_host gradients_kept_once gradients_library gradients_linking gradients_of_given_derivatives gradients_of_loops_that_end gradients_of_marks gradients_of_methods gradients_of_own_contexts gradients_only_back gradients_packs gradients_pointers gradients_pointers_named gradients_reverse gradients_shapes gradients_twice gradients_types gradients_unrolled gradients_zero_forward hidden_fields_left_out hidden_fields_that_start in_place_gradients indexes_that_are_never_reached instructions_for_elements interface_arguments interface_combinations interface_values interfaces kinds_of_resources lambdas lambdas_in_methods lambdas_outside_of_bodies late_lengths library_collections library_functional library_glsl library_neural library_numerics library_numerics_gradients linking lists matrices_in_both_orders members_of_members members_of_modules methods_named_like_components named_instructions names nested_assignments normalized_numbers numbers numbers_with_methods one_value_in_a_list opened_names operators operators_of_programs operators_on_flags optional_constraints optional_from_list optionals optionals_of_pointers optionals_that_are_never_there order_of_operands orders_of_operands overloads_of_members pack_ends packs packs_named_twice parts_beside_constructors parts_of_unknown_types parts_that_lists_leave_out places places_of_equal_types pointers pointers_that_start_empty pointers_with_layouts quads recursion ref_accessors replaced_defaults results sizes sizes_of_generic_structs sizes_of_interface_values sizes_with_static_variables small_floats spirv_blocks spirv_instructions static_members static_order statics_that_start_late statics_that_start_with_variables statics_with_constructors structs structs_whose_fields_are_hidden texts this_as_a_name thrown_address truth_of_numbers tuple_values tuples types types_among_values unsigned_words values_that_structs_promise variables_written_as_their_base vectors vectors_generic vectors_of_one vectors_of_vectors written_numbers }

/// The specification lets programs use every word of the language for something else. Upstream converts to the type here.
#[test]
fn functions_can_have_the_name_of_a_type() {
    let printed = crate::common::run_source(
        "float half(float x) { return x / 2; }
        float half(int x) { return x / 4.0; }
        void main() { half h = 3; printf(\"%f %f %f\\n\", half(3.0), half(3), float(h)); }",
    );
    assert_eq!(printed, "1.500000 0.750000 3.000000\n");
}

/// Only an extension can do that. The function is in front of it, so that somebody asks for the type before the extension is looked at.
#[test]
fn an_extension_can_name_the_derivative_that_the_compiler_makes() {
    let printed = crate::common::run_source(
        "struct Pair { float a; float b; }
        float first(Pair.Differential d) { return d.a; }
        extension Pair : IDifferentiable { typealias Differential = Differential; }
        [Differentiable] float product(Pair p) { return p.a * p.b; }
        void main()
        {
            Pair p = { 3, 5 };
            Pair.Differential d = { 1, 10 };
            printf(\"%f %f\\n\", fwd_diff(product)(diffPair(p, d)).d, first(d));
        }",
    );
    assert_eq!(printed, "35.000000 1.000000\n");
}

/// Upstream refuses this, but looking for a name in a circle ends as soon as every namespace has been seen.
#[test]
fn namespaces_can_open_each_other() {
    let printed = crate::common::run_source(
        "namespace left { using right; int four() { return 4; } }
        namespace right { using left; int five() { return four() + 1; } }
        using right;
        void main() { printf(\"%d %d\\n\", four(), five()); }",
    );
    assert_eq!(printed, "4 5\n");
}

/// A text cannot run here. That matters only when something needs its result, as with every other target.
#[test]
fn unused_text_of_a_target_does_not_stop_a_program() {
    let source = |needed: &str| {
        format!(
            "__target_intrinsic(cpp, \"@\") [__readNone] int broken() {{ return 5; }}
            void main()
            {{
                int kept[4];
                for (int i = 0; i < 4; i++) kept[i] = i + broken();
                int sum = 0;
                for (int i = 0; i < 4; i++) sum += kept[i];
                printf(\"%d\\n\", {needed});
            }}"
        )
    };
    assert_eq!(crate::common::run_source(&source("7")), "7\n");
    // The body must not stand in for the text, because the two may differ.
    let sources = [("test.slang", source("sum"))];
    let answer =
        crate::common::session(&sources).compile(&crate::common::request_to_run("test.slang"));
    let codes: Vec<String> = answer.messages.iter().map(|m| m.code.to_string()).collect();
    assert_eq!(codes, ["S0001"]);
}

/// Upstream has these only for SPIR-V.
#[test]
fn cooperative_vectors_can_lie_in_shared_memory_of_other_types() {
    let printed = crate::common::run_source(
        "groupshared uint words[16];
        groupshared float2 pairs[8];
        groupshared half small[16];
        void main()
        {
            CoopVec<half, 6>(1.0h, 2.0h, 3.0h, 4.0h, 5.0h, -6.0h).storeAny(words, 4);
            let v = CoopVec<half, 3>.loadAny(words, 10);
            printf(\"%g %g %g %x %x\\n\", v[0], v[1], v[2], words[1], words[2]);
            CoopVec<float, 3>(1.5, 2.5, 3.5).storeAny(pairs, 4);
            printf(\"%g %g %g\\n\", pairs[0].y, pairs[1].x, pairs[1].y);
            CoopVec<uint, 2>(0x3c004000, 0x40003c00).storeAny(small, 6);
            printf(\"%g %g %g %g\\n\", small[3], small[4], small[5], small[6]);
        }",
    );
    let expected = "4 5 -6 40003c00 44004200\n1.5 2.5 3.5\n2 1 1 2\n";
    assert_eq!(printed, expected);
}

#[test]
fn every_program_in_the_folder_has_a_test() {
    let mut found: Vec<String> = std::fs::read_dir(folder())
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e != "txt"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().into())
        .collect();
    found.sort();
    assert_eq!(found, ALL);
}

/// A program in which a line is missing has mistakes that nobody chose, and must lead to messages instead of a crash.
#[test]
fn broken_programs_are_reported() {
    for name in ALL {
        let whole = sources(name);
        let main = &whole[0].0;
        let counts = whole.iter().map(|(_, text)| text.lines().count());
        let all = counts.enumerate();
        let places = all.flat_map(|(file, n)| (1..n).step_by(7).map(move |line| (file, line)));
        for (broken, left_out) in places {
            let mut sources = whole.clone();
            let lines = whole[broken].1.lines().enumerate();
            let rest = lines.filter(|(i, _)| *i != left_out);
            sources[broken].1 = rest.map(|(_, l)| format!("{l}\n")).collect();
            let mut session = crate::common::session(&sources);
            let answer = session.compile(&request(main));
            let failed = answer.status == slag::Status::Failed;
            assert!(
                answer.status == slag::Status::Ok || failed,
                "{name}, {}, line {left_out}",
                whole[broken].0
            );
            assert_eq!(failed, answer.outputs[0].program.is_none());
        }
    }
}
