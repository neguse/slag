//! What sets of capabilities do with each other. The names and their meaning are data of upstream.

use slag_ir::{Cap, Lack, Lang, Need, Stage};

fn need(name: &str) -> Need {
    Cap::find(name).expect(name).need()
}

/// What code needs that needs all of these.
fn all(names: &[&str]) -> Need {
    names.iter().fold(Need::default(), |n, c| n.and(&need(c)))
}

fn cap(name: &str) -> Cap {
    Cap::find(name).unwrap()
}

#[test]
fn names_are_known_with_and_without_the_mark_of_the_library() {
    assert_eq!(cap("sm_6_0").name(), "sm_6_0");
    assert!(cap("_sm_6_0").is_internal());
    assert_eq!(cap("_sm_6_0").public_name(), "sm_6_0");
    assert_eq!(Cap::find("sm_6_99"), None);
    assert_eq!(Cap::find(""), None);
}

#[test]
fn a_name_says_what_each_target_needs() {
    assert_eq!(
        format!("{:?}", need("fragmentshaderbarycentric")),
        "{sm_6_1 || GL_EXT_fragment_shader_barycentric || metal || spvFragmentBarycentricKHR}"
    );
    assert_eq!(
        format!("{:?}", need("raytracing_position")),
        "{anyhit/closesthit + GL_EXT_ray_tracing + GL_EXT_ray_tracing_position_fetch || anyhit/closesthit + spvRayTracingPositionFetchKHR}"
    );
}

#[test]
fn the_same_set_is_equal_however_it_was_made() {
    assert_eq!(
        all(&["hlsl", "fragment", "_sm_6_2"]),
        all(&["_sm_6_2", "fragment"])
    );
    let (a, b) = (all(&["hlsl", "fragment"]), all(&["spirv_1_4", "compute"]));
    assert_eq!(a.or(&b), b.or(&a));
    // Stages that need the same are one entry, no matter in which order they came.
    let (v, f, c) = (
        all(&["metal", "vertex"]),
        all(&["metal", "fragment"]),
        all(&["metal", "compute"]),
    );
    assert_eq!(v.or(&f).or(&c), c.or(&v).or(&f));
    assert_eq!(format!("{:?}", v.or(&f)), "{vertex/fragment + metal}");
}

#[test]
fn needing_both_leaves_what_both_have() {
    let both = need("hlsl_spirv").and(&need("glsl_spirv"));
    assert_eq!(both, need("spirv"));
    assert_eq!(Need::default().and(&need("wgsl")), need("wgsl"));
    let never = need("fragment").and(&need("compute"));
    assert!(never.is_impossible());
    assert!(!never.is_empty());
    // What is impossible stays so.
    assert!(never.and(&need("hlsl")).is_impossible());
    // Here a target keeps what it had when nothing of it would be left.
    let mixed = all(&["hlsl", "fragment"]).or(&all(&["spirv", "compute"]));
    let kept = mixed.and_where_possible(&need("compute"));
    assert_eq!(kept, mixed);
}

#[test]
fn either_keeps_all_targets_and_adds_up_for_the_same_one() {
    let n = need("hlsl").or(&need("_sm_6_3")).or(&need("metal"));
    assert_eq!(n, need("_sm_6_3").or(&need("metal")));
    let n = need("_sm_6_3").or(&all(&["hlsl", "vertex", "_sm_6_6"]));
    assert!(n.covers(&all(&["vertex", "_sm_6_6"])));
    assert!(!n.covers(&all(&["fragment", "_sm_6_6"])));
}

#[test]
fn of_two_cases_for_one_target_the_switch_needs_the_smaller() {
    let (old, new) = (need("_sm_6_6"), need("_sm_6_2"));
    assert_eq!(old.or_weaker(&new, false), Ok(new.clone()));
    assert_eq!(new.or_weaker(&old, false), Ok(new.clone()));
    let (a, b) = (
        need("_GL_KHR_shader_subgroup_vote"),
        need("_GL_KHR_shader_subgroup_ballot"),
    );
    assert_eq!(a.or_weaker(&b, false), Err(a.clone()));
    assert_eq!(a.or_weaker(&new, false), Ok(a.or(&new)));
    // With stages, each stage has its own cases.
    let (v, f) = (all(&["_sm_6_6", "vertex"]), all(&["hlsl", "fragment"]));
    assert_eq!(v.or_weaker(&f, true), Ok(v.or(&f)));
}

#[test]
fn a_declaration_allows_its_code_only_what_it_names() {
    let said = need("_sm_6_2");
    assert_eq!(said.allows(&need("_sm_6_0"), false), Ok(()));
    assert_eq!(said.allows(&need("hlsl_spirv"), false), Ok(()));
    assert_eq!(
        said.allows(&need("hlsl_spirv"), true),
        Err(Lack::Beyond(cap("spirv")))
    );
    assert_eq!(
        said.allows(&need("_sm_6_4"), false),
        Err(Lack::Features([cap("_sm_6_4")].into()))
    );
    assert_eq!(
        need("hlsl_spirv").allows(&need("hlsl"), false),
        Err(Lack::Target(cap("spirv")))
    );
    assert_eq!(
        need("hlsl").allows(&all(&["hlsl", "fragment"]), false),
        Err(Lack::Stage {
            stage: cap("vertex"),
            target: cap("hlsl")
        })
    );
    assert_eq!(Need::default().allows(&need("wgsl"), true), Ok(()));
}

#[test]
fn a_target_takes_the_case_that_uses_most_of_what_it_has() {
    let cases = |names: &[&str]| -> Vec<Option<Cap>> {
        let case = |n: &&str| (*n != "default").then(|| cap(n));
        names.iter().map(case).collect()
    };
    let new = need("_sm_6_6");
    let of_hlsl = cases(&["default", "hlsl", "_sm_6_2", "_sm_6_8", "spirv"]);
    assert_eq!(new.best_case(&of_hlsl), Some(2));
    assert_eq!(need("hlsl").best_case(&of_hlsl), Some(1));
    assert_eq!(need("wgsl").best_case(&of_hlsl), Some(0));
    assert_eq!(need("wgsl").best_case(&cases(&["hlsl"])), None);
    // The first of two equal cases stays.
    assert_eq!(new.best_case(&cases(&["hlsl", "hlsl"])), Some(0));
    // A case for one stage counts wherever that stage exists.
    let stage = need("spirv").and(&Need::of_stage(Stage::Compute));
    assert_eq!(stage.best_case(&cases(&["fragment", "compute"])), Some(1));
}

#[test]
fn every_language_and_stage_has_its_capability() {
    for lang in Lang::ALL {
        assert!(Need::of_lang(lang).only_target().is_some(), "{lang:?}");
    }
    for &stage in Stage::ALL {
        assert_eq!(Need::of_stage(stage).common_stages().len(), 1, "{stage:?}");
    }
}
