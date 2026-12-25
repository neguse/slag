//! What Direct3D does not allow is an error for DXIL, and a warning for HLSL, whose compiler may write code for other devices.

mod common;

use common::*;
use slag::base::{List, Severity};
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, CodeTarget, EntryRequest, Target};

const SHADERS: &str = include_str!("messages/limits_of_direct3d.slang");

fn compile(lang: Lang, name: &str, stage: Stage) -> Answer {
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
    session(&[("m.slang", SHADERS)]).compile(&r)
}

#[test]
fn hlsl_warns_about_what_dxil_refuses() {
    let entries = [
        ("crowd", Stage::Compute, "E55204"),
        ("element", Stage::Compute, "E55204"),
        ("order", Stage::Compute, "E55204"),
        ("share", Stage::Compute, "E55204"),
        ("slopes", Stage::Compute, "E31211"),
        ("deep", Stage::Compute, "E31210"),
        ("forever", Stage::Compute, "E55204"),
        ("side", Stage::Fragment, "E55204"),
        ("nothing", Stage::Amplification, "E55204"),
        ("twice", Stage::Amplification, "E55204"),
    ];
    assert_eq!(entries.len(), SHADERS.matches("[shader(").count());
    for (name, stage, code) in entries {
        let [hlsl, dxil] = [Lang::Hlsl, Lang::Dxil].map(|lang| compile(lang, name, stage));
        let said = |a: &Answer| -> Vec<_> {
            let all = a.messages.iter();
            all.map(|m| (m.severity, m.code.to_string(), m.text.to_string()))
                .collect()
        };
        let [warned, refused] = [said(&hlsl), said(&dxil)];
        let [(Severity::Warning, first, what)] = &warned[..] else {
            panic!("{name}: {warned:?}");
        };
        assert_eq!(first, code, "{name}");
        let same = (Severity::Error, first.clone(), what.clone());
        assert_eq!(refused, [same], "{name}");
        assert_eq!(
            (hlsl.outputs[0].code.len(), dxil.outputs[0].code.len()),
            (1, 0)
        );
    }
}
