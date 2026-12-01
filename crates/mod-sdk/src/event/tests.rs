use super::*;
use legaia_expansion_format::cutscene::CutsceneSection;
use legaia_expansion_format::map::ExitTarget;

fn compile_ok(text: &str) -> Compiled {
    let mut out = Compiled::default();
    let errs = compile("t.event", text, &mut out);
    assert!(errs.is_empty(), "{errs:#?}");
    out
}

fn errors(text: &str) -> Vec<String> {
    let mut out = Compiled::default();
    compile("t.event", text, &mut out)
        .into_iter()
        .map(|e| e.to_string())
        .collect()
}

#[test]
fn a_script_compiles_to_the_steps_toml_writes() {
    let script = r#"
# A greeting.
cutscene greet {
    title "Greeting"
    map harbor
    letterbox true
    on talk master
    on zone [1, 2, 3, 4] once press id=dock

    fade black 0
    camera tile=[7, 2] pitch=-20 frames=0
    fade clear 40
    move master to=[7, 9] run nowait
    face player toward=master
    say welcome on_choice=["yes", ""]
    if flag met and not flag angry goto yes else no
    label yes
    give_item 12 2
    bgm 5
    warp map deck stairs
    label no
    end
}
"#;
    let toml_form = r#"
[cutscenes.greet]
title = "Greeting"
map = "harbor"
letterbox = true
steps = [
  { do = "fade", to = "black", frames = 0 },
  { do = "camera", focus = { tile = [7, 2] }, pitch = -20.0, frames = 0 },
  { do = "fade", to = "clear", frames = 40 },
  { do = "move", actor = "master", to = [7, 9], run = true, wait = false },
  { do = "face", actor = "player", toward = "master" },
  { do = "say", line = "welcome", on_choice = ["yes", ""] },
  { do = "branch", requires = { flags = ["met"], flags_clear = ["angry"] }, goto = "yes", otherwise = "no" },
  { do = "label", name = "yes" },
  { do = "give_item", item = 12, count = 2 },
  { do = "bgm", bgm = { kind = "bgm", id = 5 } },
  { do = "warp", to = { kind = "map", map = "deck", spawn = "stairs" } },
  { do = "label", name = "no" },
  { do = "end" },
]
"#;
    let want: CutsceneSection = toml::from_str(toml_form).unwrap();
    let got = compile_ok(script);
    assert_eq!(got.cutscenes, want.cutscenes);
    assert_eq!(got.hooks.len(), 2);
    assert!(matches!(&got.hooks[0].kind, HookKind::Talk { npc } if npc == "master"));
    assert!(matches!(
        &got.hooks[1].kind,
        HookKind::Zone { map, rect: [1, 2, 3, 4], once: true, press: true, id, .. }
            if map == "harbor" && id == "dock"
    ));
    // Every step remembers its line.
    let at = |f: &str| {
        got.origins
            .iter()
            .find(|(_, x, _)| x == f)
            .map(|(_, _, o)| o.line)
    };
    assert_eq!(at("cutscenes.greet.steps[0]"), Some(10));
    assert_eq!(at("cutscenes.greet.steps[12]"), Some(22));
}

#[test]
fn inline_text_and_ask_generate_lines() {
    let got = compile_ok(
        r#"
cutscene c {
    say "Hello.\nSecond row." speaker="Guide"
    ask "Climb?" "Yes" -> up "No" -> continue
    banner "The Tower" id=tower_title
    label up
}
"#,
    );
    let c = &got.cutscenes["c"];
    assert_eq!(
        c.steps[0],
        Step::Say {
            line: "c_1".into(),
            on_choice: vec![]
        }
    );
    assert_eq!(
        c.steps[1],
        Step::Say {
            line: "c_2".into(),
            on_choice: vec!["up".into(), String::new()]
        }
    );
    assert_eq!(got.lines["c_1"].text, "Hello.\nSecond row.");
    assert_eq!(got.lines["c_1"].speaker.as_deref(), Some("Guide"));
    assert_eq!(got.lines["c_2"].choices.len(), 2);
    assert_eq!(got.lines["tower_title"].text, "The Tower");
}

#[test]
fn tracks_compile_beside_the_main_steps() {
    let got = compile_ok(
        "cutscene c {\n    start_track pan\n    join pan\n    track pan {\n        camera actor=player frames=30\n    }\n}\n",
    );
    let c = &got.cutscenes["c"];
    assert_eq!(c.steps.len(), 2);
    assert_eq!(c.tracks["pan"].steps.len(), 1);
}

#[test]
fn errors_name_the_line_and_what_to_write() {
    let e = errors("cutscene c {\n    mvoe player to=[1, 1]\n}\n");
    assert!(e[0].starts_with("t.event:2: `mvoe` is not a step"), "{e:?}");
    let e = errors("cutscene c {\n    move player tu=[1, 1]\n}\n");
    assert!(e[0].contains("`move` has no key `tu`"), "{e:?}");
    let e = errors("cutscene c {\n    wait\n}\n");
    assert!(e[0].contains("missing field `frames`"), "{e:?}");
    let e = errors("cutscene c {\n    wait 10 20\n}\n");
    assert!(e[0].contains("too many values for `wait`"), "{e:?}");
    let e = errors("cutscene c {\n    on zone [1, 1, 2, 2]\n}\n");
    assert!(e[0].contains("needs the cutscene's `map`"), "{e:?}");
    let e = errors("cutscene c {\n    say hi\n");
    assert!(e[0].contains("not closed"), "{e:?}");
    let e = errors("say hi\n");
    assert!(e[0].contains("outside a cutscene"), "{e:?}");
    let e = errors("cutscene c {\n    if goto x\n}\n");
    assert!(e[0].contains("`if` needs a condition"), "{e:?}");
}

#[test]
fn every_verb_takes_exactly_the_keys_its_step_has() {
    let schema = schemars::schema_for!(Step);
    let v = serde_json::to_value(&schema).unwrap();
    let variants = v["oneOf"].as_array().expect("Step is a oneOf");
    let mut seen = 0;
    for var in variants {
        let props = var["properties"].as_object().expect("properties");
        let name = props["do"]["const"]
            .as_str()
            .or_else(|| props["do"]["enum"][0].as_str())
            .expect("do tag");
        let verb = verb(name).unwrap_or_else(|| panic!("no verb for step `{name}`"));
        let mut want: Vec<&str> = props
            .keys()
            .map(String::as_str)
            .filter(|k| *k != "do")
            .collect();
        want.sort_unstable();
        let mut have: Vec<&str> = keys(verb).collect();
        have.sort_unstable();
        assert_eq!(have, want, "keys of `{name}`");
        seen += 1;
    }
    assert_eq!(seen, VERBS.len(), "a verb with no step");
}

#[test]
fn the_sample_packs_cutscenes_decompile_and_compile_back() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packs/sample/cutscenes.toml"
    );
    let s: CutsceneSection = toml::from_str(&std::fs::read_to_string(dir).unwrap()).unwrap();
    assert!(!s.cutscenes.is_empty());
    for (id, c) in &s.cutscenes {
        let text = decompile(id, c).unwrap_or_else(|| {
            panic!(
                "cutscene `{id}` did not round-trip:\n{}",
                super::render(id, c)
            )
        });
        assert!(text.starts_with(&format!("cutscene {id} {{")));
    }
}

#[test]
fn a_warp_to_a_retail_scene_reads_back() {
    let got = compile_ok("cutscene c {\n    warp scene town01 30 91 facing=4 then=next\n}\n");
    let Step::Warp {
        to: ExitTarget::Retail { tile, facing, .. },
        then,
    } = &got.cutscenes["c"].steps[0]
    else {
        panic!("a warp");
    };
    assert_eq!((*tile, *facing), (Some([30, 91]), 4));
    assert_eq!(then.as_deref(), Some("next"));
    let line = step_line(&got.cutscenes["c"].steps[0]);
    assert_eq!(line, "warp scene town01 30 91 facing=4 then=next");
}
