//! What Direct3D does not allow is an error for DXIL, and a warning for HLSL, whose compiler may write code for other devices.

mod common;

use common::*;
use slag::base::{List, Severity};
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, CodeTarget, EntryRequest, Target};

/// Compiles one shader of a page for a target.
fn compile(source: &str, lang: Lang, name: &str, stage: Stage) -> Answer {
    let mut r = request("m.slang");
    r.entries.push(EntryRequest {
        module: 0,
        name: text(name),
        stage: Some(stage),
        arguments: List::new(),
    });
    let mut platform = Platform::new(lang);
    platform.version = (6, 8);
    r.targets = List::from([Target::Code(CodeTarget::new(platform))]);
    session(&[("m.slang", source)]).compile(&r)
}

/// Both say the same, in the same place, for each of the shaders.
fn check(source: &str, entries: &[(&str, Stage, &str)]) {
    assert_eq!(entries.len(), source.matches("[shader(").count());
    for &(name, stage, code) in entries {
        let [hlsl, dxil] = [Lang::Hlsl, Lang::Dxil].map(|lang| compile(source, lang, name, stage));
        let said = |a: &Answer, severity: Severity| -> Vec<_> {
            assert!(
                a.messages.iter().all(|m| m.severity == severity),
                "{name}: {}",
                pages(a)
            );
            let all = a.messages.iter();
            let all = all.map(|m| (m.code.to_string(), m.place.line, m.text.to_string()));
            let mut all: Vec<_> = all.collect();
            all.sort();
            all
        };
        let warned = said(&hlsl, Severity::Warning);
        assert!(!warned.is_empty(), "{name}");
        assert!(warned.iter().all(|w| w.0 == code), "{name}: {warned:?}");
        assert_eq!(said(&dxil, Severity::Error), warned, "{name}");
        assert_eq!(
            (hlsl.outputs[0].code.len(), dxil.outputs[0].code.len()),
            (1, 0)
        );
    }
}

#[test]
fn hlsl_warns_about_what_dxil_refuses() {
    use Stage::*;
    check(
        include_str!("messages/limits_of_direct3d.slang"),
        &[
            ("crowd", Compute, "E55204"),
            ("masses", Compute, "E55204"),
            ("element", Compute, "E55204"),
            ("order", Compute, "E55204"),
            ("share", Compute, "E55204"),
            ("slopes", Compute, "E31211"),
            ("deep", Compute, "E31210"),
            ("forever", Compute, "E55204"),
            ("side", Fragment, "E55204"),
            ("nothing", Amplification, "E55204"),
            ("twice", Amplification, "E55204"),
        ],
    );
    check(
        include_str!("messages/what_direct3d_lacks.slang"),
        &[
            ("prints", Compute, "E55204"),
            ("stops", Compute, "E55204"),
            ("follows", Fragment, "E55204"),
            ("counts", Compute, "E55204"),
            ("shares", Compute, "E55204"),
            ("notes", Compute, "E36107"),
        ],
    );
    check(
        include_str!("messages/inputs_of_direct3d.slang"),
        &[
            ("covered", Fragment, "E55204"),
            ("between", Fragment, "E55204"),
            ("full", Fragment, "E55204"),
            ("elsewhere", Fragment, "E55204"),
            ("crowded", Vertex, "E55204"),
            ("ninth", Fragment, "E55204"),
        ],
    );
    check(
        include_str!("messages/stages_of_direct3d.slang"),
        &[
            ("patches", Hull, "E55204"),
            ("vertices", Geometry, "E55204"),
            ("numbers", Geometry, "E55204"),
            ("runs", Geometry, "E55204"),
            ("counted", Mesh, "E55204"),
            ("countedTwice", Mesh, "E55204"),
            ("unwritten", Mesh, "E55204"),
            ("large", Mesh, "E55204"),
            ("sometimes", Amplification, "E55204"),
            ("again", Amplification, "E55204"),
        ],
    );
}
