use mxs::play::*;
#[path = "audit/watch.rs"]
mod watch;
use std::{
    env, fs,
    io::{self, BufRead, Write},
    path::PathBuf,
    time::Instant,
};
fn main() {
    std::thread::Builder::new()
        .stack_size(12 * 1024 * 1024)
        .spawn(play)
        .unwrap()
        .join()
        .unwrap()
}
fn play() {
    let args: Vec<PathBuf> = env::args_os().map(PathBuf::from).collect();
    let t = Instant::now();
    let (mut p, mut mixer) = Player::new(&args[1], &args[2]).unwrap();
    let output = &args[3];
    fs::create_dir_all(output).unwrap();
    let mut frame = 0;
    let mut peak = 0.0f32;
    println!(
        "boot {:.2}s {:?} @{}",
        t.elapsed().as_secs_f32(),
        p.host.resolution(),
        p.fps
    );
    let mut rendered = 0;
    let mut watch = None;
    for l in io::stdin().lock().lines() {
        for line in l.unwrap().split(';').map(str::trim) {
            let c: Vec<_> = line.split_whitespace().collect();
            if c.is_empty() {
                continue;
            }
            let mut advance = 0;
            let at = || Some((c[1].parse().unwrap(), c[2].parse().unwrap()));
            match c[0] {
                "watch" => {
                    watch = Some(std::rc::Rc::new(std::cell::RefCell::new(
                        watch::Watch::default(),
                    )))
                }
                "report" => watch.as_ref().expect("start watch first").borrow().report(),
                "ui" => {
                    let ev = &p.host.events;
                    let msg = ev.shown_message().map(|m| m.lines.plain());
                    println!(
                        "F{frame} album={} back={} choices={:?} msg={msg:?}",
                        p.album_exit_visible(),
                        p.host.input.cancel,
                        ev.shown_choices().map(|v| (&v.options, v.cursor))
                    );
                }
                "albumback" => p.hold_album_back(c[1] == "1"),
                "wheel" => p.input.wheel = c[1].parse().unwrap(),
                "labels" => {
                    let from = c[1].parse::<i32>().unwrap();
                    let to = c[2].parse::<i32>().unwrap();
                    for (id, item) in p.host.events.world.pictures.iter() {
                        if !(from..=to).contains(&id) || item.look.opacity == 0 {
                            continue;
                        }
                        let content = match &item.source {
                            wolf_core::PictureSource::Text(t) => t.plain(),
                            wolf_core::PictureSource::File(name) => name.clone(),
                            _ => continue,
                        };
                        println!(
                            "F{frame} #{id} ({},{}) {:?}",
                            item.look.x, item.look.y, content
                        );
                    }
                }
                "page" => {
                    let ev = &p.host.events;
                    let slots = [12050, 12070, 12090, 12110]
                        .into_iter()
                        .filter(|&i| {
                            ev.world
                                .pictures
                                .get(i)
                                .is_some_and(|pic| pic.look.opacity > 0)
                        })
                        .count();
                    println!(
                        "F{frame} page={} slots={slots} paging={} stack={:?}",
                        ev.world.common_selves.int(131, 11) + 1,
                        p.page_list_visible(),
                        ev.interpreter.call_stack()
                    );
                }
                "exit" => return,
                "run" => advance = c[1].parse::<u64>().unwrap(),
                "reset" => p.reset(),
                "out" => p.input.pos = None,
                "scale" => p.host.set_ui_scale(c[1].parse().unwrap()),
                "clear" => p.clear(),
                "hold" => p.input.held = c[1].parse().unwrap(),
                "hover" => p.input.pos = at(),
                "mousedown" => p.hold_mouse(c[1].parse().unwrap(), c[2].parse().unwrap()),
                "mouseup" => p.hold_mouse(-1, -1),
                "tap" => {
                    p.input.pos = at();
                    p.pulse(TAP);
                    advance = 12;
                }
                "rightclick" => {
                    p.input.pos = at();
                    p.pulse(RIGHT_CLICK);
                    advance = 12;
                }
                "pulse" => {
                    p.pulse(c[1].parse().unwrap());
                    advance = 12;
                }
                "answer" => p.answer(Some(c.get(1).unwrap_or(&"").to_string())),
                "backup" => {
                    let path = mxs::saves::export_zip(&args[2], "test").unwrap();
                    fs::copy(path, output.join("backup.zip")).unwrap();
                }
                "import" => {
                    let path = output.join(c[1]);
                    println!(
                        "import {} slots",
                        mxs::saves::import_zip(&args[2], &path, &p.host).unwrap()
                    );
                    p.reset();
                }
                "badzip" => {
                    let path = output.join(c[1]);
                    assert!(mxs::saves::import_zip(&args[2], &path, &p.host).is_err());
                }
                "bench" => {
                    let n = c[1].parse::<usize>().unwrap();
                    let now = Instant::now();
                    for _ in 0..n {
                        p.step();
                        p.frame();
                        frame += 1;
                        rendered += 1;
                    }
                    println!(
                        "bench {:.2} ms / frame",
                        now.elapsed().as_secs_f64() * 1000. / n as f64
                    );
                }
                "shot" => {
                    let f = p.frame();
                    rendered += 1;
                    let mut file = fs::File::create(output.join(format!("{}.rgba", c[1]))).unwrap();
                    let bytes: &[u8] = bytemuck::cast_slice(&f.pixels);
                    file.write_all(bytes).unwrap();
                    std::fs::write(
                        output.join(format!("{}.dim", c[1])),
                        format!("{} {}", f.width, f.height),
                    )
                    .unwrap();
                    println!("{} {}x{}", c[1], f.width, f.height);
                }
                "info" => {
                    println!(
                        "frame={frame} rendered={rendered} map={} mouse={:?} assist={} entry={} exit={} peak={} message={} choices={}",
                        p.host.events.map_id,
                        p.input.pos,
                        p.host.script_ui_active(),
                        p.host.text_entry.is_some(),
                        p.host.should_exit,
                        peak,
                        p.host.events.shown_message().is_some(),
                        p.host.events.shown_choices().is_some()
                    );
                }
                _ => panic!("bad test command {line}"),
            }
            for i in 0..advance {
                if let Some(w) = &watch {
                    watch::Watch::before(w, &mut p);
                }
                p.step();
                frame += 1;
                for _ in 0..96000 / p.fps {
                    if let Some(s) = mixer.next() {
                        peak = peak.max(s.abs());
                    }
                }
                if watch.is_some() || i % 8 == 0 || i + 1 == advance {
                    p.frame();
                    rendered += 1;
                }
                if let Some(w) = &watch {
                    w.borrow_mut().observe(&p);
                }
                if p.host.should_exit {
                    println!("requested exit");
                    break;
                }
            }
        }
        println!("ok {frame}");
        io::stdout().flush().unwrap()
    }
}
