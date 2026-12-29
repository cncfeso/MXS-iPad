//! Desktop-only QA. Trace instruction locations and failed loads, never image data.
use mxs::play::Player;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};
use wolf_core::{
    CommandTrace, TraceHandle, TraceIndex, TraceSink, TraceSpace, TraceValue, VarWriteTrace,
};

#[derive(Default)]
pub struct Watch {
    map: u32,
    maps: BTreeSet<u32>,
    events: BTreeSet<u32>,
    pictures: BTreeMap<((Option<u32>, u32, u32, u32, u32), Vec<i32>), u64>,
    values: BTreeMap<u32, BTreeSet<i32>>,
    failed: BTreeSet<String>,
    filenames: BTreeSet<String>,
    cmds: u64,
    steps: u64,
}
impl TraceSink for Watch {
    fn command(&mut self, c: &CommandTrace<'_>) {
        self.cmds += 1;
        if let Some(id) = c.common_event {
            self.events.insert(id);
        }
        if c.code == 150 {
            let key = match c.common_event {
                Some(id) => (Some(id), 0, 0, 0, c.ip),
                None => (None, self.map, c.event, c.page, c.ip),
            };
            *self.pictures.entry((key, c.args.to_vec())).or_default() += 1;
        }
    }
    fn var_write(&mut self, w: &VarWriteTrace<'_>) {
        if let (TraceSpace::Common, TraceIndex::Slot(i @ (124 | 227)), TraceValue::Int(v)) =
            (w.space, w.index, w.new)
        {
            self.values.entry(i).or_default().insert(v);
        }
    }
}
impl Watch {
    pub fn before(this: &Rc<RefCell<Self>>, p: &mut Player) {
        let ev = &mut p.host.events;
        ev.world.trace = TraceHandle::new(this.clone());
        let mut x = this.borrow_mut();
        x.map = ev.map_id;
        x.maps.insert(ev.map_id);
        x.steps += 1;
        for i in [124, 227] {
            x.values
                .entry(i)
                .or_default()
                .insert(ev.world.variables.globals.get(&i).copied().unwrap_or(0));
        }
    }
    pub fn observe(&mut self, p: &Player) {
        // Sample the live names too, including those expanded from text variables.
        for (_, item) in p.host.events.world.pictures.iter() {
            if let wolf_core::PictureSource::File(name)
            | wolf_core::PictureSource::Window { file: name, .. } = &item.source
                && !name.is_empty()
                && !self.filenames.contains(name)
            {
                self.filenames.insert(name.clone());
            }
        }
        for name in p.host.missing_pictures() {
            self.failed.insert(format!("pic {name}"));
        }
        for name in p.host.missing_sprites() {
            self.failed.insert(format!("sprite {name}"));
        }
        for name in p.host.missing_images() {
            self.failed.insert(format!("inline {name:?}"));
        }
    }
    pub fn report(&self) {
        println!(
            "WATCH steps={} commands={} maps={:?} variables={:?} events={} pictures={} failed={}",
            self.steps,
            self.cmds,
            self.maps,
            self.values,
            self.events.len(),
            self.pictures.len(),
            self.failed.len()
        );
        println!("WCE {:?}", self.events.iter().copied().collect::<Vec<_>>());
        for file in &self.filenames {
            println!("FILE {file:?}");
        }
        for s in &self.failed {
            println!("FAIL {s}");
        }
        for (((id, m, e, p, pc), args), hits) in &self.pictures {
            let key = match id {
                Some(n) => format!("E{n}"),
                None => format!("A{m}.{e}.{p}"),
            };
            println!("LOC {key} {pc} {hits} {args:?}");
        }
    }
}
