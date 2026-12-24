//! Compares the pages that people read with expected ones, for programs with typical mistakes.
//!
//! With `SLAG_BLESS=1` the expected pages are written anew. What changes has to be read then, because these texts are what a user sees.

mod common;

use slag::ir::{Lang, Platform};
use std::path::Path;

fn check(name: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages");
    let files = ["slang", "glsl"].map(|e| format!("{name}.{e}"));
    let file = files.iter().find(|f| folder.join(f).exists()).unwrap();
    let sources = common::sources(&folder.join(file));
    // Some mistakes show only when the functions are put together for an entry point.
    let text = &sources[0].1;
    let mut request = match text.contains("[shader(") {
        true if text.contains(" main(") => common::request_to_run(file),
        _ => common::request(file),
    };
    // Without a function `main` all entry points are compiled, for a target that has every stage or for those that the first line names.
    if text.contains("[shader(") && request.entries.is_empty() {
        let first = text.lines().next().unwrap();
        let langs = first.strip_prefix("// targets: ").unwrap_or("spirv");
        let targets = langs.split(' ').map(|name| {
            // A shader model can follow, as in `hlsl-6.10`.
            let (name, version) = name.split_once('-').unwrap_or((name, ""));
            let lang = Lang::ALL.into_iter().find(|l| l.name() == name).unwrap();
            let mut platform = Platform::new(lang);
            if let Some((major, minor)) = version.split_once('.') {
                platform.version = (major.parse().unwrap(), minor.parse().unwrap());
            }
            slag::Target::Code(slag::CodeTarget::new(platform))
        });
        request.targets = targets.collect();
    }
    request.complete = true;
    request.experimental = [
        "__func_extension",
        "import slang.raytracing.",
        "import slang.numerics",
        "import slang.neural",
    ]
    .iter()
    .any(|w| sources[0].1.contains(w));
    let answer = common::session(&sources).compile(&request);
    let pages = common::pages(&answer);
    let expected = folder.join(format!("{name}.txt"));
    if std::env::var_os("SLAG_BLESS").is_some() {
        std::fs::write(&expected, &pages).unwrap();
        return;
    }
    let wanted = std::fs::read_to_string(&expected).unwrap();
    for (i, (a, b)) in pages.lines().zip(wanted.lines()).enumerate() {
        assert_eq!(a, b, "line {} of {name}.txt", i + 1);
    }
    assert_eq!(pages, wanted);
}

macro_rules! messages {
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

messages! { accesses accessors assertions_in_loops atomics atomics_hlsl attributes bases_of_other_modules bitfields blocks blocks_of_parameters broken_floats buffers calls capabilities capabilities_of_values choices_of_vectors chosen_resources chosen_resources_threads circles circles_of_calls class_references class_stand_ins classes code_in_functions com compound_assignments constant_arguments constant_parameters constants_in_blocks constants_of_targets constraint_types constraints constraints_not_met constraints_of_packs coop_gradients coop_in_interfaces coop_matrices coop_matrices_elsewhere coop_matrices_functions coop_matrices_gradients coop_matrices_hlsl coop_matrices_hlsl_shared coop_matrices_in_bytes coop_matrices_in_memory coop_matrices_metal coop_matrices_metal_loops coop_matrices_scopes coop_matrices_sizes coop_products coop_products_order coop_vectors core_words cycles defaults_of_generics derivative_bodies derivative_links derivative_losses derivative_repetitions derivative_types derivatives dyn_rules endless entries_beside_errors enum_values errors exposed_types fewest_parameters float_conversions foreign_words from_zero functions_as_values generic_assertions generic_counts generic_parameters glsl_counters glsl_ignored glsl_images glsl_layouts glsl_memory glsl_outputs glsl_values hidden_fields hit_objects hit_vendors host_circles host_constants host_defaults imports_in_a_circle impossible_values indices instructions interface_contents interface_receivers interface_values interfaces kernels labels lambdas language_lines large_integers late_assertions late_constants late_lengths lengths_of_targets library_modules library_neural library_neural_arrays link_time linking lists literals loop_heads loops_over_lists loose_data matrix_words meanings members_of_members memory_orders mesh_indices mesh_parameters mesh_words missing_returns missing_returns_strict missing_signs modules names numbers objects own_circles pack_copies pack_ends pack_lengths pack_limits pack_shapes packs places_without_host pointers promised_members push_constants qualifiers raw_texts ray_attributes ray_parameters ray_payloads ray_programs ray_queries ray_variables ray_variables_computed ray_variables_of_stages receivers references refused_values register_words registers repeats requirements_generic resources_in_elements resources_never_set results same_variable_twice semantics shared_parameters shared_semantics shared_words sizes sizes_unknown spirv_blocks spirv_blocks_modes spirv_blocks_rays spirv_blocks_types spirv_blocks_written spirv_instruction_attributes spirv_instructions spirv_instructions_rays spirv_instructions_types statements static_resources structs_never_set tags_of_enums target_code target_code_bodies target_code_declarations target_code_derivatives target_code_refusals target_code_snippets target_code_statics target_code_statics_replaced target_code_words thread_groups types_as_values types_of_the_program types_with_one_name unchangeable_receivers uniform_results unknown_functions unreachable_code unrolled_by_words unrolled_by_words_removed unrolled_loops unset_beside_errors unset_globals unset_outputs unset_variables values values_between_stages values_of_targets volatile_removed volatile_words warnings words_against_each_other words_of_attributes words_out_of_place }

#[test]
fn every_file_in_the_folder_has_a_test() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages");
    let mut found: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "slang" || e == "glsl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().into())
        .collect();
    found.sort();
    assert_eq!(found, ALL);
}
