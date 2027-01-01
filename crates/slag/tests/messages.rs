//! Compares the pages that people read with expected ones, for programs with typical mistakes.
//!
//! With `SLAG_BLESS=1` the expected pages are written anew. What changes has to be read then, because these texts are what a user sees.

use crate::common::assert_same;
use slag::ir::{BindClass, Lang, Platform, Rules, Stage};
use slag::{Answer, EntryRequest, Message, Packing, Request, Session};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The folder with the programs and the pages.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages")
}

fn check(name: &str) {
    let files = ["slang", "glsl", "hlsl"].map(|e| format!("{name}.{e}"));
    let file = files.iter().find(|f| folder().join(f).exists()).unwrap();
    let sources = crate::common::sources(&folder().join(file));
    // Some mistakes show only when the functions are put together for an entry point.
    let text = &sources[0].1;
    let first = text.lines().next().unwrap();
    let named = first.strip_prefix("// targets: ");
    let mut request = match named {
        None if text.contains("[shader(") && text.contains(" main(") => {
            crate::common::request_to_run(file)
        }
        _ => crate::common::request(file),
    };
    // Without a function `main` all entry points are compiled, for a target that has every stage or for those that the first line names.
    if text.contains("[shader(") && request.entries.is_empty() {
        let targets = named.unwrap_or("spirv").split(' ').map(|name| {
            // A shader model can follow, as in `hlsl-6.10`.
            let (name, version) = name.split_once('-').unwrap_or((name, ""));
            let lang = Lang::ALL.into_iter().find(|l| l.name() == name).unwrap();
            let mut platform = Platform::new(lang);
            if let Some((major, minor)) = version.split_once('.') {
                platform.version = (major.parse().unwrap(), minor.parse().unwrap());
            }
            code(platform)
        });
        request.targets = targets.collect();
    }
    request.complete = true;
    request.experimental = first != "// experimental: no"
        && [
            "__func_extension",
            "import slang.raytracing.",
            "import slang.collections",
            "import slang.numerics",
            "import slang.neural",
            "import experimental.",
        ]
        .iter()
        .any(|w| text.contains(w));
    let mut session = crate::common::session(&sources);
    let answer = session.compile(&request);
    compare(name, &shown(&answer.messages));
    says_the_same(&mut session, &sources, &request, &answer);
    for m in &answer.messages {
        assert!(
            m.place.line > 0,
            "this message does not say where\n{}",
            m.page
        );
        assert!(
            text.contains('$') || !has_lost_a_name(m),
            "this message has a number in the place of a generic parameter\n{}",
            m.page
        );
    }
    follow_all(&sources, &request, &answer.messages);
}

/// Asks for the same again, also when the checks of the modules are known, and for each target by itself.
///
/// A session remembers a lot, and none of that may show.
fn says_the_same(s: &mut Session, sources: &[(String, String)], request: &Request, a: &Answer) {
    assert_same(&s.compile(request), a, "the second time");
    let mut other = crate::common::session(sources);
    assert!(other.provide_checks(&s.checks()));
    assert_same(&other.compile(request), a, "with known checks");
    for (i, t) in request.targets.iter().enumerate().skip(1) {
        let mut one = request.clone();
        one.targets = slag::base::List::from([t.clone()]);
        let alone = crate::common::session(sources).compile(&one);
        assert_same(&s.compile(&one), &alone, "a target after all others");
        let status = (a.outputs[i].status, alone.outputs[0].status);
        assert_eq!(status.0, status.1, "beside others, and alone");
    }
}

/// Whether something like `$0` stands in a message. That is a generic parameter whose name nobody knew where the message was made.
fn has_lost_a_name(m: &Message) -> bool {
    let places = m.labels.iter().chain(&m.notes).map(|l| &l.text);
    let mut texts = places.chain(&m.help).chain([&m.text]);
    texts.any(|t| {
        let mut after = t.split('$').skip(1);
        after.any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
    })
}

fn follow_all(sources: &[(String, String)], request: &Request, messages: &[Message]) {
    for i in 0..messages.len() {
        let m = &messages[i];
        if m.fixes.is_empty() {
            continue;
        }
        // Only an editor can make the edit, so the page has to say in words what to change.
        let is_said = !m.help.is_empty()
            || m.labels.iter().any(|l| !l.text.is_empty())
            || m.fixes
                .iter()
                .any(|f| !f.replacement.is_empty() && m.text.contains(&*f.replacement));
        assert!(is_said, "this message hides its edit\n{}", m.page);
        follow(sources, request, messages, i);
    }
}

/// Makes the edits that one message offers and compiles again. The message has to be gone, and nothing else may be wrong than before.
fn follow(sources: &[(String, String)], request: &Request, before: &[Message], which: usize) {
    let m = &before[which];
    let mut sources = sources.to_vec();
    let mut fixes: Vec<_> = m.fixes.iter().collect();
    // The last one goes first, so that the places of the others stay right.
    fixes.sort_by_key(|f| std::cmp::Reverse((f.place.line, f.place.column)));
    for f in fixes {
        let (_, text) = sources
            .iter_mut()
            .find(|s| s.0 == f.place.path.as_str())
            .unwrap_or_else(|| panic!("an edit without a file\n{}", m.page));
        let at = |line: u32, column: u32| {
            let above = text.split_inclusive('\n').take(line as usize - 1);
            above.map(str::len).sum::<usize>() + column as usize - 1
        };
        let part = at(f.place.line, f.place.column)..at(f.place.end_line, f.place.end_column);
        text.replace_range(part, &f.replacement);
    }
    let after = crate::common::session(&sources).compile(request);
    let mut known: Vec<_> = before.iter().map(|m| (&m.code, &m.text)).collect();
    known.remove(which);
    for new in &after.messages {
        match known.iter().position(|k| *k == (&new.code, &new.text)) {
            Some(i) => _ = known.remove(i),
            None => panic!("the edit for\n{}\nleads to\n{}", m.page, new.page),
        }
    }
}

fn code(platform: Platform) -> slag::Target {
    slag::Target::Code(slag::CodeTarget::new(platform))
}

/// All messages as people see them, and the numbers that only programs see: a note has none on the page.
fn shown(messages: &[Message]) -> String {
    let mut out: String = messages.iter().map(|m| format!("{}\n", m.page)).collect();
    let notes: BTreeSet<&str> = messages
        .iter()
        .flat_map(|m| m.rows.lines())
        .filter(|row| row.split('\t').nth(1) == Some("note"))
        .filter_map(|row| row.split('\t').next())
        .collect();
    let own: BTreeSet<&str> = messages.iter().map(|m| m.code.as_str()).collect();
    // A remark that upstream does not make has no number.
    let others: Vec<&str> = notes
        .difference(&own)
        .copied()
        .filter(|n| *n != "E")
        .collect();
    if !others.is_empty() {
        out += &format!("{NOTES}{}\n", others.join(" "));
    }
    out
}

/// Starts the last line of a page, because a note shows its number only to a program that reads the messages.
const NOTES: &str = "numbers of notes: ";

fn compare(name: &str, pages: &str) {
    for row in pages.lines() {
        // Only a row of the source begins with its number.
        let number = row.split_once('|').map(|(n, _)| n.trim().parse::<u32>());
        let is_text = !matches!(number, Some(Ok(_)));
        // One message is about the character itself.
        let has_other_quotes = row.replace("'`'", "").contains('`');
        assert!(
            !(is_text && has_other_quotes),
            "code stands in single quotes, but not in\n{row}"
        );
    }
    let expected = folder().join(format!("{name}.txt"));
    if std::env::var_os("SLAG_BLESS").is_some() {
        std::fs::write(&expected, pages).unwrap();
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

messages! { accesses accessors addresses_without_bytes alignments arguments_that_nobody_reads arguments_to_convert arrays_of_resources_on_metal arrays_of_textures_in_wgsl arrays_on_the_heap arrays_too_long_for_browsers arrays_without_elements arrays_without_length arrays_without_length_expanded assertions_in_loops assertions_without_texts atomics atomics_hlsl atomics_metal atomics_of_other_types attachments_on_metal attachments_twice attributes attributes_behind_words attributes_behind_words_2025 attributes_in_functions attributes_in_macros attributes_of_wgsl attributes_overlooked barriers_that_some_threads_miss bases_in_the_wrong_place bases_of_other_modules bases_without_values bindings bindings_of_d3d bindings_of_sets bitfields bits_of_floats bits_of_floats_in_atomics bits_of_interfaces bits_of_nothing blocks blocks_from_zero blocks_in_blocks_on_metal blocks_of_parameters broken_floats broken_text buffers calls calls_with_unfitting_types calls_without_a_meaning capabilities capabilities_added_up capabilities_in_order capabilities_of_values capabilities_overlooked casts_of_zero casts_of_zero_202c changes_in_ref_accessors choices_of_vectors chosen_resources chosen_resources_threads circles circles_of_calls claims_behind_claims claims_repeating_constraints class_references class_stand_ins classes clocks_on_direct3d code_in_functions coercions_that_are_missing coherent_memory colors_that_do_not_blend com com_interfaces compound_assignments conditions constant_arguments constant_parameters constants_computed constants_in_blocks constants_in_calls constants_of_targets constraint_types constraints constraints_not_met constraints_of_packs constraints_that_name_their_own_members constructors_in_extensions constructors_without_derivative containers containers_in_fields coop_gradients coop_in_interfaces coop_matrices coop_matrices_elsewhere coop_matrices_functions coop_matrices_gradients coop_matrices_hlsl coop_matrices_hlsl_shared coop_matrices_in_bytes coop_matrices_in_memory coop_matrices_in_meshes coop_matrices_metal coop_matrices_metal_loops coop_matrices_scopes coop_matrices_sizes coop_matrices_without_groups coop_products coop_products_order coop_vectors cooperative_places core_words corners_of_primitives cycles defaults_of_generics defaults_of_missing_members depth_tests_elsewhere derivable_functions derivative_bodies derivative_functions derivative_links derivative_losses derivative_marks derivative_repetitions derivative_types derivatives derivatives_by_hand derivatives_elsewhere derivatives_in_place derivatives_of_aborts derivatives_of_members derivatives_of_places derivatives_without_room digits_cut_off digits_of_zero directives divisions_by_zero dropped_values dyn_conformances dyn_rules elements_that_are_no_numbers endless ends_inside_of_defer entries_beside_errors entries_beside_missing_modules entry_points_with_one_name enum_values errors experimental_apply exposed_types extended_types extensions_about_bigger_types extensions_for_other_values extensions_not_allowed extensions_not_imported extensions_of_functions extensions_of_other_modules extensions_of_own_assembly extensions_of_unknown_types factors_of_patches factors_that_do_not_fit factors_with_numbers far_offsets features_of_shader_models fewest_parameters fields_behind_late_arrays fields_only_known_to_extensions fields_that_refer files_read_again files_that_are_cut_off first_values_from_heaps float_conversions foreign_words fours_that_a_target_does_not_form from_zero functions_as_values functions_of_doubles functions_of_patches gathers_of_long_integers generic_assertions generic_counts generic_members_that_differ generic_parameters geometry_without_vertices glsl_counters glsl_ignored glsl_images glsl_images_of_the_library glsl_layout_words glsl_layouts glsl_literals glsl_memory glsl_module glsl_module_202c glsl_module_hlsl glsl_outputs glsl_qualifiers glsl_said_later glsl_unread glsl_values group_memory_in_derivatives group_sizes_on_direct3d handles_in_wgsl hashable hidden_fields hidden_fields_inside hidden_fields_of_lists hit_objects hit_objects_that_move hit_vendors hits_that_rays_carry host_circles host_constants host_defaults hull_without_points image_formats image_formats_unknown images_in_browsers imports_in_a_circle imports_with_endings impossible_values includes_in_a_circle indexes_from_calls indexes_known_late indexes_without_effect indices indices_that_do_not_fit inputs_of_direct3d instructions instructions_of_other_stages interface_contents interface_receivers interface_values interfaces interfaces_between_stages interfaces_to_ask_for invariant_outputs kernels keywords_as_names labels lambdas lambdas_outside_of_bodies language_lines languages_of_parts large_integers last_numbers late_assertions late_constants late_lengths lengths_between_stages lengths_known_late_on_metal lengths_nobody_knows lengths_of_arrays lengths_of_targets lengths_with_casts library_modules library_neural library_neural_arrays limits_of_direct3d limits_of_interface_values lines_with_large_numbers link_time linking lists lists_for_enums lists_in_memory literals locations_of_long_vectors locations_of_some_fields locations_without_a_number long_integers_in_no_order long_tables loop_heads loop_steps loops_over_lists loops_without_an_end loose_data macro_calls macro_definitions macros_that_double macros_without_end many_candidates marks_at_other_places marks_without_effect matrix_words meanings members_of_elements members_of_members members_that_differ members_with_angles members_without_derivative members_without_their_variables memory_orders mesh_indices mesh_parameters mesh_payloads_without_members mesh_words meshes_without_room missing_returns missing_returns_strict missing_signs modules more_numbers_than_fit names names_around_types names_in_namespaces names_of_attributes names_of_generic_parameters names_of_other_languages names_to_declare needs_behind_mistakes needs_of_types nesting no_bits nodes nodes_and_barriers nodes_and_generics nodes_and_texels nodes_and_values nodes_beside_matrices nodes_elsewhere nodes_in_a_variable nodes_in_other_stages nodes_of_d3d nodes_only_on_d3d nodes_sent_before nodes_that_are_chosen nodes_that_are_gone nodes_with_results nodes_without_groups nodes_without_the_module not_on_every_device number_names numbers numbers_in_wgsl numbers_of_arguments numbers_of_types numbers_on_metal numbers_past_the_last numbers_too_long_for_targets numbers_with_methods numbers_with_other_sizes objects objects_from_the_host objects_on_a_gpu offsets_from_tables offsets_of_members one_component_decides one_type_for_a_tile only_the_first_part operators_in_types operators_on_flags operators_without_meaning optional_resources outlets_as_values outlets_in_holders outlets_in_memory outlets_kept outlets_never_set outlets_read outputs_at_one_place outputs_of_geometry outputs_of_meshes outputs_of_meshes_read outputs_of_meshes_unknown own_circles own_ways_back pack_copies pack_ends pack_lengths pack_limits pack_shapes pack_sizes packed_components packs parameters_with_defaults parameters_without_types parts_made_of_themselves parts_of_combined_textures parts_of_tuples parts_of_vertices_on_metal places_for_blending places_in_fixed_values places_without_host planes_of_both_kinds pointers pointers_never_set pointers_to_no_variable pointers_to_two_memories positions_of_vertices pragma_warnings pragma_warnings_at_the_end pragmas precise_values printed_places printed_values promised_members push_constants pushed_values qualifiers queries_from_asm ranges_of_waves raw_texts raw_texts_without_an_end ray_attributes ray_parameters ray_payloads ray_programs ray_queries ray_queries_from_the_host ray_stages_without_inputs ray_stages_without_outputs ray_values_on_metal ray_variables ray_variables_computed ray_variables_of_stages ray_words_without_effect receivers ref_accessors ref_accessors_without_address references references_that_stay refused_values register_words registers registers_in_macros registers_on_vulkan repeats resources_behind_pointers resources_in_buffers resources_in_bytes resources_in_elements resources_in_empty_tuples resources_left_out resources_never_set resources_that_rays_carry resources_written_to_memory results results_of_changes results_of_ray_stages results_that_go_nowhere same_variable_twice samples_on_metal searches_without_an_end second_colors_elsewhere semantics shapes shared_parameters shared_semantics shared_words sizes sizes_of_clusters sizes_of_large_groups sizes_of_large_values sizes_of_patches sizes_of_vectors sizes_of_waves sizes_of_waves_in_browsers sizes_unknown sizes_with_static_variables small_numbers_in_browsers small_numbers_in_browsers_bytes small_shifts spirv_blocks spirv_blocks_cut spirv_blocks_holders spirv_blocks_modes spirv_blocks_numbers spirv_blocks_numbers_left spirv_blocks_numbers_unknown spirv_blocks_own_sets spirv_blocks_rays spirv_blocks_results spirv_blocks_sets spirv_blocks_types spirv_blocks_unfinished spirv_blocks_written spirv_instruction_attributes spirv_instruction_numbers spirv_instructions spirv_instructions_rays spirv_instructions_types stages_and_targets_of_cases stages_elsewhere stages_of_direct3d stages_of_entries statements static_resources static_resources_unset steps_into_pointers streams_without_members structs_never_set sums_of_floats_in_atomics tables_far_too_long tags_of_enums target_code target_code_bodies target_code_declarations target_code_derivatives target_code_refusals target_code_snippets target_code_statics target_code_statics_replaced target_code_words tessellation_of_glsl tests_after_the_shader texts_kept texts_of_aborts texts_that_are_not_known textures_of_double textures_of_long_integers textures_of_other_integers textures_read_and_written thread_groups too_many_fields too_many_numbers too_many_planes too_many_points too_old_planes too_old_shader_model too_old_stages too_old_versions two_at_one_location type_params_in_functions types_as_values types_from_values types_named_through_an_interface types_of_the_program types_that_are_not_given types_that_do_not_fit types_with_one_name types_without_an_end types_without_an_end_in_use unchangeable_receivers unfinished_code unfinished_statements uniform_results unknown_bases unknown_functions unreachable_code unrolled_by_words unrolled_by_words_removed unrolled_loops unset_behind_constants unset_globals unset_in_glsl unset_interfaces unset_outputs unset_variables values values_as_conditions values_between_stages values_in_aborts values_of_inferred_variables values_of_interfaces values_of_other_vertices values_of_targets values_of_type_void values_out_of_place values_that_are_never_there values_that_lists_leave_out values_without_bytes variables_as_numbers variables_kept variables_kept_metal variables_written_as_their_base vectors_of_themselves vectors_without_components vertices_without_positions volatile_removed volatile_words warnings waves_in_old_spirv ways_of_other_languages what_direct3d_lacks what_nodes_lack words_against_each_other words_before_several words_before_statements words_for_constants words_in_layouts words_of_attributes words_of_patches words_out_of_place words_that_are_missing writable_resources_in_vertex_shaders write_only_parameters written_through_casts wrong_characters wrong_escapes wrong_ranges_of_waves }

/// Mistakes in what a request asks for, or that need one of its settings. The programs are in a folder of their own.
#[test]
fn requests_can_be_wrong() {
    fn start(r: &mut Request, name: &str, stage: Option<Stage>) {
        r.entries.push(EntryRequest {
            module: 0,
            name: crate::common::text(name),
            stage,
            arguments: slag::base::List::new(),
        });
        r.targets = slag::base::List::from([code(Platform::new(Lang::Spirv))]);
    }
    type Change = fn(&mut Request);
    fn library(r: &mut Request, lang: Lang) {
        let version = if lang.is_d3d() { (6, 6) } else { (0, 0) };
        let mut t = slag::CodeTarget::new(Platform {
            version,
            ..Platform::new(lang)
        });
        t.library = true;
        t.separate = false;
        r.targets = slag::base::List::from([slag::Target::Code(t)]);
    }
    /// Asks for the code of one entry point in a language, with the settings that `change` makes.
    fn target(r: &mut Request, platform: Platform, change: fn(&mut slag::CodeTarget)) {
        let mut target = slag::CodeTarget::new(platform);
        change(&mut target);
        r.targets = slag::base::List::from([slag::Target::Code(target)]);
    }
    let cases: [(&str, Change); 54] = [
        ("names_of_buffers", |r| r.dialect.named_blocks = true),
        ("names_that_stay", |r| {
            start(r, "fill", None);
            let mut target = slag::CodeTarget::new(Platform::new(Lang::Hlsl));
            (target.keeps_names, target.spreads_buffers) = (true, true);
            r.targets = slag::base::List::from([slag::Target::Code(target)]);
        }),
        ("unknown_argument", |r| {
            start(r, "fill", None);
            r.entries[0].arguments.push(crate::common::text("Missing"));
        }),
        ("lossy_argument", |r| {
            start(r, "sky", Some(Stage::Miss));
            r.entries[0].arguments.push(crate::common::text("1.5"));
        }),
        ("other_stage", |r| start(r, "fill", Some(Stage::Fragment))),
        ("no_stage", |r| start(r, "fill", None)),
        ("no_entry_points", |r| {
            start(r, "fill", None);
            r.entries.clear();
        }),
        ("taken_set", |r| {
            start(r, "fill", None);
            let mut target = slag::CodeTarget::new(Platform::new(Lang::Spirv));
            target.layout.bindless_set = Some(0);
            r.targets = slag::base::List::from([slag::Target::Code(target)]);
        }),
        ("fields_without_bits", |r| r.packing = Packing::Msvc),
        ("room_behind_lists", |r| {
            start(r, "fill", None);
            let mut platform = Platform::new(Lang::Glsl);
            platform.constant_rules = Some(Rules::D3dConstant);
            target(r, platform, |_| {});
        }),
        ("shifted_registers", |r| {
            start(r, "fill", None);
            let mut target = slag::CodeTarget::new(Platform::new(Lang::Spirv));
            target.layout.shifts.push(slag::layout::Shift {
                class: BindClass::ResourceRegister,
                set: None,
                by: 3,
            });
            r.targets = slag::base::List::from([slag::Target::Code(target)]);
        }),
        ("registers_below_zero", |r| {
            start(r, "paint", None);
            target(r, Platform::new(Lang::Spirv), |t| {
                t.layout.shifts.push(slag::layout::Shift {
                    class: BindClass::ConstantRegister,
                    set: None,
                    by: -2,
                });
            });
        }),
        ("missing_entry", |r| start(r, "fil", None)),
        ("objects_everywhere", |r| {
            start(r, "fill", None);
            r.ignore_capabilities = true;
        }),
        ("containers_everywhere", |r| {
            start(r, "fill", None);
            r.ignore_capabilities = true;
        }),
        ("texel_buffers_on_wgsl", |r| {
            start(r, "fill", None);
            r.ignore_capabilities = true;
            r.targets = slag::base::List::from([code(Platform::new(Lang::Wgsl))]);
        }),
        ("resources_appended", |r| {
            start(r, "fill", None);
            r.ignore_capabilities = true;
            r.targets = slag::base::List::from([code(Platform::new(Lang::Metal))]);
        }),
        ("rays_everywhere", |r| {
            start(r, "fill", None);
            r.ignore_capabilities = true;
            r.targets = slag::base::List::from([code(Platform::new(Lang::Metal))]);
        }),
        ("scenes_by_address", |r| {
            start(r, "fill", None);
            r.ignore_capabilities = true;
            r.targets = slag::base::List::from([code(Platform::new(Lang::Hlsl))]);
        }),
        ("texels_everywhere", |r| {
            start(r, "paint", None);
            r.ignore_capabilities = true;
            r.targets = slag::base::List::from([code(Platform::new(Lang::Wgsl))]);
        }),
        ("texels_far_away", |r| {
            start(r, "paint", None);
            r.ignore_capabilities = true;
            r.targets = slag::base::List::from([code(Platform::new(Lang::Wgsl))]);
        }),
        ("lengths_of_matrices", |r| {
            start(r, "fill", None);
            r.ignore_capabilities = true;
            r.targets = slag::base::List::from([code(Platform::new(Lang::Metal))]);
        }),
        ("factors_everywhere", |r| {
            start(r, "turned", None);
            start(r, "named", None);
            r.ignore_capabilities = true;
        }),
        ("inputs_everywhere", |r| {
            start(r, "turned", None);
            start(r, "nested", None);
            r.ignore_capabilities = true;
            r.targets = slag::base::List::from([code(Platform::new(Lang::Hlsl))]);
        }),
        ("shaders_without_a_stage", |r| start(r, "Both", None)),
        ("shaders_of_another_stage", |r| {
            start(r, "Sky", Some(Stage::ClosestHit));
        }),
        ("structs_that_are_no_shaders", |r| {
            start(r, "Color", Some(Stage::Miss));
        }),
        ("functions_with_inputs_of_shaders", |r| {
            start(r, "sky", Some(Stage::Miss));
        }),
        ("choices_of_types", |r| {
            start(r, "main", None);
            r.report_sites = true;
        }),
        ("distances_in_a_heap", |r| {
            start(r, "main", None);
            target(r, Platform::new(Lang::Spirv), |t| {
                let heap = slag::ir::Cap::find("spvDescriptorHeapEXT");
                t.capabilities.push(heap.unwrap());
                t.heap_strides.resource = slag::emit::spirv::HeapStride::Bytes(4);
            });
        }),
        ("profiles_of_another_stage", |r| {
            start(r, "main", None);
            target(r, Platform::new(Lang::Hlsl), |t| {
                t.profile = slag::Profile::named("ps_6_6");
            });
        }),
        ("versions_that_nobody_has", |r| {
            start(r, "main", None);
            target(r, Platform::new(Lang::Metal), |t| {
                t.layout.platform.version = (3, 9);
            });
        }),
        ("inputs_that_metal_lacks", |r| {
            start(r, "paint", None);
            target(r, Platform::new(Lang::Metal), |_| {});
        }),
        ("positions_never_given", |r| {
            start(r, "move", None);
            r.warnings.show([38052]);
        }),
        ("values_that_differ_between_threads", |r| {
            start(r, "main", None);
            r.checks_uniformity = true;
        }),
        ("values_between_vertices", |r| {
            start(r, "main", Some(Stage::Fragment));
        }),
        ("lists_at_the_end_of_blocks", |r| {
            start(r, "main", Some(Stage::Compute));
            target(r, Platform::new(Lang::Hlsl), |_| {});
        }),
        ("exported_functions", |r| library(r, Lang::Hlsl)),
        ("exported_bits", |r| library(r, Lang::Dxil)),
        ("exported_ends", |r| library(r, Lang::Dxil)),
        ("exported_names", |r| library(r, Lang::Hlsl)),
        ("exported_in_hlsl", |r| library(r, Lang::Hlsl)),
        ("exported_from_glsl", |r| library(r, Lang::Hlsl)),
        ("exported_resources_in_dxil", |r| library(r, Lang::Dxil)),
        ("exported_on_metal", |r| library(r, Lang::Metal)),
        ("exported_steps_on_metal", |r| library(r, Lang::Metal)),
        ("exported_without_a_stage", |r| library(r, Lang::Metal)),
        ("exported_buffers_in_glsl", |r| library(r, Lang::Glsl)),
        ("exported_images_in_glsl", |r| library(r, Lang::Glsl)),
        ("exported_steps_in_glsl", |r| library(r, Lang::Glsl)),
        ("exported_waits_in_glsl", |r| library(r, Lang::Glsl)),
        ("exported_fields_in_glsl", |r| library(r, Lang::Glsl)),
        ("exported_in_wgsl", |r| library(r, Lang::Wgsl)),
        ("exported_lanes_in_wgsl", |r| library(r, Lang::Wgsl)),
    ];
    let folder = folder().join("requests");
    for (name, change) in cases {
        let files = ["slang", "glsl"].map(|ending| format!("{name}.{ending}"));
        let file = files.into_iter().find(|f| folder.join(f).exists()).unwrap();
        let source = std::fs::read_to_string(folder.join(&file)).unwrap();
        let mut request = crate::common::request(&file);
        request.complete = true;
        request.experimental = true;
        change(&mut request);
        let sources = [(file, source)];
        let answer = crate::common::session(&sources).compile(&request);
        compare(&format!("requests/{name}"), &shown(&answer.messages));
        follow_all(&sources, &request, &answer.messages);
    }
}

/// What the interpreter says about a run that the host has not prepared well.
#[test]
fn runs_can_be_wrong() {
    let run = |name: &str, options: slag::interp::Options| {
        let file = format!("{name}.slang");
        let source = std::fs::read_to_string(folder().join("requests").join(&file)).unwrap();
        let sources = [(file.as_str(), source)];
        let answer =
            crate::common::session(&sources).compile(&crate::common::request_to_run(&file));
        let p = answer.outputs[0].program.as_ref().unwrap();
        let fault = slag::interp::dispatch(
            &slag::interp::Program::new(&p.module, &p.names).unwrap(),
            slag::ir::EntryId(0),
            [1, 1, 1],
            &mut slag::interp::Host::new(),
            &options,
            &mut slag::base::Meter::unlimited(),
        )
        .unwrap_err();
        compare(&format!("requests/{name}"), &shown(&p.explain(&fault)));
    };
    let usual = slag::interp::Options::default();
    run("buffers_that_are_missing", usual);
    run(
        "too_much_text",
        slag::interp::Options {
            max_text: 16,
            ..usual
        },
    );
}

/// The document explains the rules for messages with an example, which has to be what people get.
#[test]
fn the_example_in_the_document_is_real() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/architecture.md");
    let text = std::fs::read_to_string(path).unwrap();
    let rules = text.split_once("\n### 表示の規則\n").unwrap().1;
    let block = |after: &str| {
        let rest = rules.split_once(after).unwrap().1;
        rest.split_once("\n```").unwrap().0.to_string() + "\n"
    };
    let source = block("\n```hlsl\n");
    let answer = crate::common::session(&[("main.slang", source)])
        .compile(&crate::common::request("main.slang"));
    let page = block("宣言の書き方を示す。\n\n```text\n");
    assert_eq!(shown(&answer.messages).trim_end(), page.trim_end());
}

#[test]
fn every_file_in_the_folder_has_a_test() {
    let mut found: Vec<String> = std::fs::read_dir(folder())
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e == "slang" || e == "glsl" || e == "hlsl")
        })
        .map(|p| p.file_stem().unwrap().to_str().unwrap().into())
        .collect();
    found.sort();
    assert_eq!(found, ALL);
}

/// Files whose numbers of five digits are something else: words of SPIR-V, capabilities, and errors of the protocol for editors.
///
/// The names that upstream gives to numbers also stand for those that slag never says.
const OTHER_NUMBERS: [&str; 7] = [
    "slag-ir/src/spirv/grammar.rs",
    "slag-emit/src/spirv/names.rs",
    "slag-emit/src/dxil/debug.rs",
    "slag-ir/src/caps_table.rs",
    "slag-lsp/src/server.rs",
    "slag-cli/src/names.rs",
    "slag-cli/src/errors.rs",
];

/// Numbers in other files that are no numbers of messages.
const NO_MESSAGES: [&str; 5] = ["E10000", "E32768", "E65535", "E65599", "E90000"];

/// S0002 says that the compiler itself is wrong, so no program is a sample of it.
const NO_SAMPLES: [&str; 1] = ["S0002"];

/// Calls behind which a number of a message stands, however small it is.
const REPORTS: [&str; 7] = [
    "error",
    "error_at",
    "warning",
    "note_code",
    "upstream",
    "Wrong",
    "wrong",
];

/// A number that stands on no page is a message that nobody has read.
#[test]
fn every_number_has_a_sample() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut given = BTreeSet::new();
    let mut shown = BTreeSet::new();
    for one in std::fs::read_dir(crates).unwrap() {
        let one = one.unwrap().path();
        // The judge writes down the numbers of upstream.
        if one.ends_with("slag-conformance") {
            continue;
        }
        for file in files(&one.join("src")) {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let code = text.split("\n#[cfg(test)]\nmod ").next().unwrap();
            if !OTHER_NUMBERS.iter().any(|other| file.ends_with(other)) {
                given.extend(numbers_of_messages(code));
            }
        }
        // Only a page shows what a person reads. A test that asks for a number says nothing about the words.
        for file in files(&one.join("tests")) {
            if file.extension().is_some_and(|e| e == "txt") {
                shown.extend(numbers_shown(&std::fs::read_to_string(&file).unwrap()));
            }
        }
    }
    let known: BTreeSet<String> = [&NO_MESSAGES[..], &NO_SAMPLES[..]]
        .concat()
        .into_iter()
        .map(String::from)
        .collect();
    assert!(given.len() > 500, "the search finds too little");
    let missing: Vec<_> = given
        .iter()
        .filter(|n| !shown.contains(*n) && !known.contains(*n))
        .collect();
    assert!(
        missing.is_empty(),
        "no page in tests/messages shows {missing:?}"
    );
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten() {
        let path = entry.unwrap().path();
        match path.is_dir() {
            true => found.extend(files(&path)),
            false => found.push(path),
        }
    }
    found
}

/// The numbers that code gives to messages: all with five digits, and smaller ones where a message is made.
fn numbers_of_messages(code: &str) -> Vec<String> {
    let mut found = Vec::new();
    // The last word, and the one in front of the parenthesis that is open now.
    let (mut last, mut call) = ("", "");
    let mut rest = code;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("//") {
            rest = rest.split_once('\n').map_or("", |r| r.1);
            continue;
        }
        if let Some(after) = rest
            .strip_prefix("'\"'")
            .or_else(|| rest.strip_prefix(r"'\''"))
        {
            rest = after;
            continue;
        }
        if let Some(raw) = rest.strip_prefix("r#\"") {
            rest = raw.split_once("\"#").map_or("", |r| r.1);
            continue;
        }
        if c == '"' {
            let mut escaped = false;
            let end = rest[1..].find(|c| {
                let ends = c == '"' && !escaped;
                escaped = c == '\\' && !escaped;
                ends
            });
            rest = end.map_or("", |end| &rest[end + 2..]);
            continue;
        }
        let end = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '.')
            .unwrap_or(rest.len());
        if end == 0 {
            if c == '(' {
                call = last;
            }
            if !c.is_whitespace() {
                last = "";
            }
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let word = &rest[..end];
        rest = &rest[end..];
        let digits = word.replace('_', "");
        if let Ok(number) = digits.parse::<u32>() {
            if call == "own" {
                found.push(format!("S{number:04}"));
            } else if (10000..100000).contains(&number) || REPORTS.contains(&call) {
                found.push(format!("E{number:05}"));
            }
        }
        last = word.rsplit('.').next().unwrap();
        if !digits.is_empty() {
            call = "";
        }
    }
    found
}

/// The numbers of the messages on a page.
fn numbers_shown(page: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in page.lines() {
        if let Some(notes) = line.strip_prefix(NOTES) {
            found.extend(notes.split(' ').map(String::from));
        }
        for word in ["error[", "warning[", "note["] {
            let number = line.strip_prefix(word).and_then(|l| l.split_once(']'));
            found.extend(number.map(|(n, _)| n.to_string()));
        }
    }
    found
}
