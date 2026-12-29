//! Isolated replay of menu commands. These fixtures live in memory, without
//! saves or a game directory writable by the interpreter. A false branch
//! preserves the source declarations without running their side effects.
use std::collections::BTreeSet;
use std::sync::Arc;
use wolf_core::{
    CommonEvents, ControlInput, EventInterpreter, EventScope, EventWorld, PictureSource,
};
use wolf_parsers::{EventCommand as Cmd, WolfString};

const SCOPE: EventScope = EventScope {
    map_id: 1,
    event_id: 1,
};
fn cmd(op: u32, args: &[i32], d: u8) -> Cmd {
    Cmd {
        command_type: op,
        int_args: args.to_vec(),
        branch_depth: d,
        str_args: vec![],
        route: None,
    }
}
fn text(mut c: Cmd, s: &str) -> Cmd {
    c.str_args = vec![WolfString(s.to_owned())];
    c
}

fn fixture(setup: &[Cmd]) -> Vec<Cmd> {
    if setup.is_empty() {
        return vec![];
    }
    let mut code = vec![cmd(111, &[1, 0, 1, 2], 0), cmd(401, &[1], 0)];
    code.extend(setup.iter().cloned().map(|mut c| {
        c.branch_depth += 1;
        c
    }));
    code.extend([cmd(0, &[], 1), cmd(499, &[], 0)]);
    code
}

fn open(world: &mut EventWorld, id: Option<u32>, code: Vec<Cmd>) -> EventInterpreter {
    let mut runner = EventInterpreter::new();
    if let Some(id) = id {
        let mut entry = world.common_events.get(id).unwrap().as_ref().clone();
        entry.commands = Arc::new(code.into());
        runner.start_common(SCOPE, &entry);
    } else {
        runner.start(SCOPE, &code);
    }
    runner.resume(&ControlInput::NONE, world);
    assert!(runner.take_unsupported().is_empty());
    runner
}
fn state(ev: &CommonEvents, id: Option<u32>, live: bool, n: i32) -> EventWorld {
    let mut world = EventWorld::default();
    world.common_events = ev.clone();
    if let Some(id) = id {
        let vars = world.common_selves.get_mut(id);
        for v in 10..=12 {
            assert!(vars.set_int(v, n));
        }
        if live {
            for v in 5..=9 {
                assert!(vars.set_string(v, &format!("实时C{v}")));
            }
        }
    }
    if live {
        for v in 0..=22 {
            assert!(
                world
                    .variables
                    .set_string(3_000_000 + v, &format!("实时S{v}"))
            );
        }
    }
    world.variables.globals.insert(49, n);
    world
}

#[derive(Default)]
pub struct Stats {
    pub menus: usize,
    pub slots: usize,
    pub visible: [usize; 2],
    pub styled: usize,
    pub buttons: usize,
    pub buttons_tested: usize,
    pub followed: usize,
}
fn plain_slot(raw: &str) -> bool {
    raw.starts_with(r"\s[") || raw.starts_with(r"\cself[")
}
fn styled(raw: &str) -> bool {
    raw.starts_with(r"\f[")
        && raw
            .split_once(']')
            .is_some_and(|(_, rest)| plain_slot(rest))
}
fn live_tag(raw: &str) -> Option<String> {
    let slot = raw.split('\\').next_back()?;
    if let Some(v) = slot.strip_prefix("cself[") {
        return Some(format!("实时C{}", v.trim_end_matches(']')));
    }
    slot.strip_prefix("s[")
        .map(|v| format!("实时S{}", v.trim_end_matches(']')))
}

fn has_text(s: &str) -> bool {
    !s.trim().is_empty() && !s.contains('\u{fffd}') && !s.contains("<<ERROR>>")
}
fn menu(code: &mut Vec<Cmd>, menu: &Cmd) {
    let mut c = menu.clone();
    c.branch_depth = 0;
    code.push(c);
    // Replace only the bodies with distinct receipts. Preserve 102's actual
    // count, templates and cancel header. qa/audit.py also checks every
    // original 401 case number against the ordinal used here.
    for pos in 0..menu.str_args.len() as i32 {
        let key = pos + 2;
        code.extend([
            cmd(401, &[key], 0),
            cmd(121, &[2_000_978, key, 0, 0], 1),
            cmd(0, &[], 1),
        ]);
    }
    code.extend([cmd(499, &[], 0), cmd(0, &[], 0)]);
}
impl Stats {
    pub fn check(&mut self, ev: &CommonEvents, id: Option<u32>, list: &[Cmd]) {
        for (at, c) in list.iter().enumerate() {
            if c.command_type == 150
                && c.str_args.first().is_some_and(|s| styled(s.as_str()))
                && c.int_args[0] & 0xff == 32
                && at > 0
                && list[at - 1].command_type == 150
                && list[at - 1].int_args[0] & 0xff == 0
            {
                self.button(ev, id, list, at);
            }
            if c.command_type != 102 {
                continue;
            }
            self.menus += 1;
            self.slots += c.str_args.len();
            let special = c.str_args.iter().filter(|s| styled(s.as_str())).count();
            self.styled += special;
            let setup = if special > 0 { &list[..at] } else { &[] };
            let mut program = fixture(setup);
            menu(&mut program, c);
            for live in [false, true] {
                let mut world = state(ev, id, live, 4);
                let before = (world.common_selves.clone(), world.variables.globals.clone());
                let runner = open(&mut world, id, program.clone());
                let expected: Vec<_> = c
                    .str_args
                    .iter()
                    .enumerate()
                    .filter(|(_, label)| live || !plain_slot(label.as_str()))
                    .collect();
                assert_eq!(
                    runner.choices().map_or(0, |v| v.options.len()),
                    expected.len(),
                    "visible count {id:?}/{at}/{live}"
                );
                assert_eq!(world.common_selves, before.0);
                assert_eq!(world.variables.globals, before.1);
                for (shown, (orig, label)) in expected.iter().enumerate() {
                    let raw = label.as_str();
                    let title = &runner.choices().unwrap().options[shown];
                    assert!(
                        has_text(title),
                        "blank or invalid {id:?}/{at}/{orig}/{live}"
                    );
                    if live && let Some(wanted) = live_tag(raw) {
                        assert_eq!(title, &wanted, "{id:?}/{at}/{orig}");
                    }
                    if !live && styled(raw) {
                        assert_eq!(world.variables.system_string(40 + *orig as u32), r"\f[20]");
                    }
                    let mut r = runner.clone();
                    let mut copy = world.clone();
                    assert!(r.set_choice_cursor(shown));
                    for _ in 0..6 {
                        r.advance_choice_window();
                    }
                    r.resume(&ControlInput::CONFIRM, &mut copy);
                    assert_eq!(
                        copy.variables.globals.get(&978),
                        Some(&(*orig as i32 + 2)),
                        "wrong case {id:?}/{at}/{shown}/{live}"
                    );
                    self.visible[usize::from(live)] += 1;
                }
                if special > 0 && at > 0 && list[at - 1].command_type == 101 {
                    let mut with = fixture(setup);
                    with.push(text(cmd(101, &[], 0), "QA"));
                    menu(&mut with, c);
                    let other = open(&mut state(ev, id, live, 4), id, with);
                    assert_eq!(
                        other.choices().unwrap().options,
                        runner.choices().unwrap().options
                    );
                    self.followed += 1;
                }
            }
        }
    }
    fn button(&mut self, ev: &CommonEvents, id: Option<u32>, list: &[Cmd], at: usize) {
        let bg = &list[at - 1];
        let label = &list[at];
        let slot = label.int_args[1];
        let Some(hit) = list[at + 1..]
            .iter()
            .find(|c| c.command_type == 124 && c.int_args.get(1..4) == Some(&[16384, slot - 1, 8]))
        else {
            return;
        };
        self.buttons += 1;
        let mut program = fixture(&list[..at - 1]);
        for mut c in [bg.clone(), label.clone(), cmd(172, &[], 0), hit.clone()] {
            c.branch_depth = 0;
            program.push(c);
        }
        for live in [false, true] {
            for value in [1, 4, 9, 14] {
                let mut world = state(ev, id, live, value);
                let _run = open(&mut world, id, program.clone());
                let button = &world.pictures.get(slot).expect("button label").source;
                let PictureSource::Text(t) = button else {
                    panic!("wrong picture type")
                };
                let title = t.plain();
                assert!(has_text(&title), "missing button {id:?}/{at}/{value}");
                if live {
                    assert_eq!(Some(title), live_tag(label.str_args[0].as_str()));
                } else if label.str_args[0].as_str().ends_with(r"\cself[9]") {
                    assert!(title.contains(&value.to_string()));
                }
                self.buttons_tested += 1;
            }
        }
    }
}

pub fn map_checks(bytes: &[u8]) {
    use wolf_parsers::WolfMap;
    let n = bytes.len();
    assert!(WolfMap::from_bytes(&bytes[..n - 1]).is_err());
    for i in [n - 1, n - 2, n - 3] {
        let mut bad = bytes.to_vec();
        bad[i] = 0x5f;
        assert!(
            WolfMap::from_bytes(&bad).is_err(),
            "accepted damaged footer"
        );
    }
    let mut extra = bytes.to_vec();
    extra.push(1);
    assert!(WolfMap::from_bytes(&extra).is_err());
    if bytes[n - 3] == 0 {
        let mut version = bytes.to_vec();
        version[20] = 0x63;
        assert!(WolfMap::from_bytes(&version).is_err());
    }
}
impl Stats {
    pub fn finish(&self, ev: &CommonEvents) {
        compare_plans(ev);
        dynamic(ev);
        println!(
            "REPLAY menus={} rows={} styled={} branches={:?} after-message={} buttons={} samples={}",
            self.menus,
            self.slots,
            self.styled,
            self.visible,
            self.followed,
            self.buttons,
            self.buttons_tested
        );
        assert_eq!(
            (
                self.menus,
                self.slots,
                self.styled,
                self.visible,
                self.buttons
            ),
            (558, 1188, 19, [1097, 1188], 11)
        );
    }
}

// Compare the recovered text with the actual output from the game's
// own assignment trees. Only run the literal/name-setting slices.
fn compare_plans(ev: &CommonEvents) {
    let mut checked = 0;
    for (id, from, to, menu_at, variants) in [
        (251, 1125, 1247, 2023, 9),
        (281, 97, 256, 259, 13),
        (328, 416, 575, 579, 13),
    ] {
        let list = &ev.get(id).unwrap().commands;
        let mut direct = list[from..to].to_vec();
        let depth = direct[0].branch_depth;
        for c in &mut direct {
            assert!(matches!(
                c.command_type,
                0 | 111 | 401 | 420 | 122 | 499 | 121 | 213
            ));
            c.branch_depth -= depth;
        }
        let mut menu_cmd = list[menu_at].clone();
        assert_eq!(menu_cmd.command_type, 102);
        menu_cmd.str_args.truncate(3);
        menu_cmd.int_args[0] = 3;
        menu(&mut direct, &menu_cmd);
        let mut missing = fixture(&list[..menu_at]);
        menu(&mut missing, &menu_cmd);
        let mut distinct = [BTreeSet::new(), BTreeSet::new(), BTreeSet::new()];
        for s in 1..=variants {
            let mut game = state(ev, Some(id), false, s);
            for n in 10..=12 {
                game.common_selves
                    .get_mut(id)
                    .set_int(n, (s - 1 + (n - 10) as i32) % variants + 1);
            }
            let mut test = game.clone();
            let a = open(&mut game, Some(id), direct.clone());
            let b = open(&mut test, Some(id), missing.clone());
            assert_eq!(
                a.choices().unwrap().options,
                b.choices().unwrap().options,
                "selector {id}/{s}"
            );
            assert_eq!(a.choices().unwrap().styles, b.choices().unwrap().styles);
            for n in 5..=7 {
                let source = game.common_selves.get(id).unwrap().string(n);
                assert!(
                    has_text(source) && test.common_selves.get(id).unwrap().string(n).is_empty()
                );
                distinct[n - 5].insert(source.to_owned());
                checked += 1;
            }
        }
        for values in distinct {
            assert_eq!(values.len(), variants as usize);
        }
    }
    println!(
        "PASS {checked} job and plan captions match original script branches, including styles"
    );
}

fn dynamic(ev: &CommonEvents) {
    // Only in RAM, change caption text, a variable, price, size, event ID,
    // location, branch order and selector. A fixed caption table cannot pass.
    let id = 42;
    for (slot, cost, size) in [(8, 33, 13), (26, 735, 22)] {
        let slot_id = 3_000_000 + slot;
        let mut menu_cmd = cmd(102, &[4], 0);
        menu_cmd.str_args = [
            r"\s[15]",
            "second",
            &format!(r"\f[{size}]\s[{slot}]"),
            "fourth",
        ]
        .iter()
        .map(|s| WolfString(s.to_string()))
        .collect();
        let mut program = vec![
            cmd(103, &[], 0),
            text(cmd(122, &[slot_id, 0], 0), r"QA-\v[49] \f[12]25G"),
            text(cmd(122, &[slot_id, 0], 0), ""),
        ];
        menu(&mut program, &menu_cmd);
        let mut world = state(ev, Some(id), false, cost);
        let r = open(&mut world, Some(id), program);
        let prompt = r.choices().unwrap();
        assert_eq!(
            prompt.options,
            vec![
                "second".to_owned(),
                format!("QA-{cost} 25G"),
                "fourth".to_owned()
            ]
        );
        assert!(world.variables.string(slot as u32).is_empty());
        assert_eq!(world.variables.system_string(42), format!(r"\f[{size}]"));
    }
    // Ambiguous sequential writes cannot be assigned to a branch. Keep the
    // original case, never invent a title or reorder the other entries.
    for prior in [
        vec![
            text(cmd(122, &[3_000_000, 0], 0), "QA1"),
            text(cmd(122, &[3_000_000, 0], 0), "QA2"),
        ],
        vec![
            text(cmd(122, &[3_000_000, 0], 0), "QA1"),
            cmd(122, &[3_000_000, 1, 3_000_001], 0),
        ],
    ] {
        let mut program = fixture(&prior);
        menu(&mut program, &text(cmd(102, &[1], 0), r"\f[16]\s[0]"));
        let r = open(&mut state(ev, None, false, 0), None, program);
        assert_eq!(r.choices().unwrap().options, vec![""]);
    }
    println!(
        "PASS changed template, variable, price, ordinal, font and event; ambiguous input left alone"
    );
}
