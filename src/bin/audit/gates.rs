//! Evaluate the original branch instructions in an isolated interpreter.
//! No game folder, save backend, rendering, texture loading or audio device.
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use wolf_core::{
    CommandTrace, CommonEvents, ControlInput, EventInterpreter, EventScope, EventWorld,
    SeededRandom, TraceHandle, TraceSink,
};
use wolf_parsers::{CommonEvent, EventCommand as Cmd, WolfString};

const SCOPE: EventScope = EventScope {
    map_id: 1,
    event_id: 1,
};
#[derive(Default)]
struct Hits(BTreeSet<(u32, u32)>);
impl TraceSink for Hits {
    fn command(&mut self, c: &CommandTrace<'_>) {
        if c.code == 150
            && let Some(ce) = c.common_event
        {
            self.0.insert((ce, c.ip));
        }
    }
}
fn empty(table: &CommonEvents, seed: u64) -> EventWorld {
    let mut world = EventWorld::default();
    world.common_events = table.clone();
    world.set_random(SeededRandom::new(seed));
    world
}
fn finish(runner: &mut EventInterpreter, world: &mut EventWorld) {
    for _ in 0..5000 {
        if !runner.is_running() {
            break;
        }
        runner.resume(&ControlInput::NONE, world);
    }
    assert!(!runner.is_running(), "fixture timeout");
    assert!(runner.take_unsupported().is_empty());
}
fn state_from_call(table: &CommonEvents, call: &Cmd) -> i32 {
    let mut w = empty(table, 0);
    let mut runner = EventInterpreter::new();
    runner.start(SCOPE, std::slice::from_ref(call));
    finish(&mut runner, &mut w);
    w.variables.globals.get(&227).copied().unwrap_or_default()
}
fn check_mode(
    table: &CommonEvents,
    id: u32,
    variable: u32,
    value: i32,
    seed: u64,
    active: bool,
) -> BTreeSet<u32> {
    let mut w = empty(table, seed);
    w.variables.globals.insert(variable, value);
    let entry = table.get(id).unwrap();
    let start = entry.may_start(&w.variables, &w.common_selves, SCOPE);
    assert_eq!(start, value >= 1);
    if !start {
        return BTreeSet::new();
    }
    let mut runner = EventInterpreter::new();
    if active && id == 354 {
        // The event first asks whether slot 2050 is in use. Set a neutral
        // placeholder in the interpreter's table. No bytes are read.
        let marker = Cmd {
            command_type: 150,
            int_args: vec![0, 2050, 0, 1, 1, 1, 255, 0, 0, 100, 0],
            branch_depth: 0,
            str_args: vec![WolfString("marker.png".into())],
            route: None,
        };
        runner.start(SCOPE, &[marker]);
        finish(&mut runner, &mut w);
        assert!(w.pictures.get(2050).is_some());
    }
    let hits = Rc::new(RefCell::new(Hits::default()));
    w.trace = TraceHandle::new(hits.clone());
    runner.start_common(SCOPE, entry);
    finish(&mut runner, &mut w);
    hits.borrow()
        .0
        .iter()
        .filter_map(|&(ce, pc)| (ce == id).then_some(pc))
        .collect()
}

pub fn test(table: &CommonEvents, events: &[CommonEvent]) {
    let w = empty(table, 0);
    assert!(
        !table
            .get(220)
            .unwrap()
            .may_start(&w.variables, &w.common_selves, SCOPE)
    );
    let mut calls = 0;
    let mut sixes = 0;
    let mut available = BTreeSet::new();
    for call in events
        .iter()
        .flat_map(|e| &e.commands)
        .filter(|c| c.command_type == 210 && c.int_args.first() == Some(&500379))
    {
        let v = state_from_call(table, call);
        assert_ne!(v, 12);
        available.insert(v);
        calls += 1;
        if call.int_args[2] == 6 {
            sixes += 1;
            assert_eq!((call.int_args[5], v), (1, 11));
            let mut hypothetical = call.clone();
            hypothetical.int_args[5] = 2;
            assert_eq!(state_from_call(table, &hypothetical), 12);
        }
    }
    assert_eq!((calls, sixes), (145, 4));
    println!(
        "PASS CE379: {calls} real calls, {sixes} group 6, modes {available:?}; synthetic alternative gives mode 12"
    );
    let target354: BTreeSet<u32> = [67, 72, 206, 211, 222, 230, 241, 249].into();
    let mut covered = BTreeSet::new();
    for value in 0..=8 {
        for seed in 0..64 {
            let pics = check_mode(table, 354, 124, value, seed, true);
            let hit: BTreeSet<_> = pics.intersection(&target354).copied().collect();
            assert_eq!(
                !hit.is_empty(),
                matches!(value, 2 | 6),
                "CE354 mode {value} seed {seed} hits {pics:?}"
            );
            if !hit.is_empty() {
                assert!(
                    hit.iter()
                        .all(|&ip| if value == 2 { ip <= 72 } else { ip >= 206 })
                );
                covered.extend(hit);
            }
        }
        assert!(check_mode(table, 354, 124, value, 42, false).is_empty());
    }
    assert_eq!(target354, covered);
    println!(
        "PASS CE354: states 0..8, 64 seeds each, 8 locations only in modes 2 and 6 when slot 2050 active"
    );
    let mut reached = 0;
    for value in 0..=18 {
        for seed in 0..64 {
            let pics = check_mode(table, 380, 227, value, seed, false);
            if pics.contains(&760) {
                assert_eq!(value, 12);
                reached += 1;
            }
            if value == 12 {
                assert_ne!(pics.contains(&748), pics.contains(&760));
            }
        }
    }
    assert!((1..64).contains(&reached));
    println!(
        "PASS CE380: states 0..18, 64 seeds each, position 760 occurs only in state 12 ({reached}/64 seeds)"
    );
}
