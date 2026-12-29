//! Read-only input for qa/audit.py. All records stay in a local pipe.
//! Run the game parser against the stock data before applying UI adaptations.
use std::{
    env,
    io::{self, BufWriter, Write},
    path::Path,
};
use wolf_host::open_dir_files;
use wolf_parsers::{EventCommand, WolfCommonEventData, WolfDatabase, WolfMap};
#[path = "audit/gates.rs"]
mod gates;
#[path = "audit/probe.rs"]
mod probe;

fn commands(w: &mut impl Write, id: &str, name: &str, commands: &[EventCommand]) -> io::Result<()> {
    writeln!(w, "event\t{id}\t{name:?}\t{}", commands.len())?;
    for (i, c) in commands.iter().enumerate() {
        let strings: Vec<_> = c.str_args.iter().map(|s| s.as_str()).collect();
        writeln!(
            w,
            "cmd\t{i}\t{}\t{}\t{:?}\t{:?}",
            c.branch_depth, c.command_type, c.int_args, strings
        )?;
    }
    Ok(())
}
fn main() -> io::Result<()> {
    let root = env::args_os().nth(1).expect("Path to extracted game data");
    let data = open_dir_files(&Path::new(&root).join("Data"));
    if env::args_os().nth(2).is_some_and(|s| s == "--check-paths") {
        use mxs::picture_paths::{FALLBACKS, with_picture_paths};
        use std::io::BufRead;
        use wolf_host::assets::{load_picture_texture, picture_image_size};
        let live = with_picture_paths(data.clone());
        let mut n = 0;
        let mut images = 0;
        let mut raw_misses = 0;
        let mut misses = 0;
        for (index, line) in io::stdin().lock().lines().enumerate() {
            let path = line?;
            n += 1;
            let raw = data.read(&path);
            let current = live.read(&path);
            if raw.is_some() {
                assert_eq!(
                    raw.as_deref().map(|b| b.len()),
                    current.as_deref().map(|b| b.len())
                );
                assert!(current == raw, "original bytes changed for entry {index}");
            } else {
                raw_misses += 1;
                if current.is_none() {
                    println!("missing\t{index}");
                    misses += 1;
                    continue;
                }
                let &(_, target) = FALLBACKS
                    .iter()
                    .find(|(p, _)| *p == path)
                    .expect("unlisted fallback");
                assert!(
                    data.read(target) == current,
                    "wrong target for entry {index}"
                );
                let (width, height) =
                    picture_image_size(live.as_ref(), &path).expect("fallback header");
                println!("resolved\t{index}\t{target}\t{width}\t{height}");
            }
            drop(raw);
            drop(current);
            let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp") {
                let picture = load_picture_texture(live.as_ref(), &path)
                    .unwrap_or_else(|| panic!("invalid picture at entry {index}"));
                assert!(picture.width > 0 && picture.height > 0);
                if FALLBACKS.iter().any(|(p, _)| *p == path) {
                    assert_eq!(
                        picture_image_size(live.as_ref(), &path),
                        Some((picture.width, picture.height))
                    );
                }
                images += 1;
            }
        }
        println!("total\t{n}\t{raw_misses}\t{misses}\t{images}");
        return Ok(());
    }
    if env::args_os().nth(2).is_some_and(|s| s == "--inventory") {
        let mut files = std::collections::BTreeSet::new();
        let mut stack = vec![String::new()];
        while let Some(dir) = stack.pop() {
            for path in data.list(&dir) {
                if !files.insert(path.clone()) {
                    continue;
                }
                if !path.contains("..")
                    && path.matches('/').count() < 8
                    && ![
                        ".png", ".mp3", ".jpg", ".jpeg", ".ogg", ".bmp", ".wav", ".dat", ".wolf",
                        ".mps", ".ttf", ".project",
                    ]
                    .iter()
                    .any(|s| path.to_lowercase().ends_with(s))
                {
                    stack.push(path);
                }
            }
        }
        for path in files {
            println!("{path:?}");
        }
        return Ok(());
    }
    if env::args_os().nth(2).is_some_and(|s| s == "--coverage") {
        use std::io::BufRead;
        let tmp = env::args_os().nth(3).expect("fresh scratch directory");
        let docs = Path::new(&tmp).join("Documents");
        assert!(!docs.exists());
        let (player, _sound) =
            mxs::play::Player::new(Path::new(&root), &docs).expect("same fonts as the app");
        let fonts = player.host.fonts.borrow();
        let mut lines = io::stdin().lock().lines();
        let glyphs = lines.next().expect("glyph list")?;
        let missing: Vec<_> = fonts
            .uncovered_chars(&glyphs)
            .iter()
            .map(|&c| c as u32)
            .collect();
        println!("glyphs\t{missing:?}");
        let mut count = 0;
        let mut total = 0usize;
        for (i, name) in lines.enumerate() {
            let name = name?;
            let Some(bytes) = data.read(&name) else {
                println!("missing\t{i}");
                continue;
            };
            if bytes.is_empty() {
                println!("empty\t{i}");
                continue;
            }
            count += 1;
            total += bytes.len();
            let known = bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                || bytes.starts_with(b"\xff\xd8")
                || bytes.starts_with(b"RIFF")
                || bytes.starts_with(b"OggS")
                || bytes.starts_with(b"ID3")
                || bytes.starts_with(b"BM")
                || matches!(bytes.get(..2),Some([0xff,b]) if b & 0xe0 == 0xe0);
            if !known {
                println!("header\t{i}");
            }
        }
        println!("readable\t{count}\t{total}");
        return Ok(());
    }
    let mut w = BufWriter::new(io::stdout().lock());
    let events = WolfCommonEventData::from_bytes(
        &data
            .read("BasicData/CommonEvent.dat")
            .expect("CommonEvent.dat"),
    )
    .expect("common events");
    let replay = env::args_os().nth(2).is_some_and(|s| s == "--replay");
    let flow = env::args_os().nth(2).is_some_and(|s| s == "--flow");
    if flow {
        use wolf_host::AssetLoader;
        let loaded = AssetLoader::load_from(Some(data.clone()));
        writeln!(w, "start\t{}", loaded.map_id.expect("boot map"))?;
        assert!(!Path::new(&root).join("Save").exists(), "expected clean bundle");
        for id in [0, 1, 2, 3, 24, 31] {
            let candidates = AssetLoader::map_file_candidates(data.as_ref(), id);
            writeln!(w, "candidates\t{id}\t{candidates:?}")?;
        }
    }
    let mut report = probe::Stats::default();
    let table = wolf_core::CommonEvents::new(&events.events);
    if env::args_os().nth(2).is_some_and(|s| s == "--gates") {
        gates::test(&table, &events.events);
        return Ok(());
    }
    for e in &events.events {
        if replay {
            report.check(&table, Some(e.id), &e.commands);
            continue;
        }
        commands(&mut w, &format!("E{}", e.id), e.name.as_str(), &e.commands)?;
        if flow {
            writeln!(
                w,
                "trigger\t{}\t{}\t{}",
                e.condition_flags, e.condition_variable, e.condition_value
            )?;
        }
    }
    let mut files = data.list("MapData");
    files.sort();
    files.dedup();
    for (m, path) in files.iter().enumerate() {
        if !path.to_lowercase().ends_with(".mps") {
            continue;
        }
        let bytes = data.read(path).expect("map file");
        let map = match WolfMap::from_bytes(&bytes) {
            Ok(map) => map,
            Err(e) => {
                writeln!(w, "unreadable\t{m}\t{path:?}\t{}\t{e:?}", bytes.len())?;
                continue;
            }
        };
        if replay {
            probe::map_checks(&bytes);
            for event in &map.events {
                for page in &event.pages {
                    report.check(&table, None, &page.commands);
                }
            }
            continue;
        }
        writeln!(w, "map\t{m}\t{path:?}\t{}", map.events.len())?;
        for e in &map.events {
            for (page, p) in e.pages.iter().enumerate() {
                commands(
                    &mut w,
                    &format!("M{m}.{}.{page}", e.id),
                    e.name.as_str(),
                    &p.commands,
                )?;
                if flow {
                    writeln!(
                        w,
                        "page\t{}\t{:?}\t{:?}\t{:?}",
                        p.trigger_type,
                        p.condition_operators,
                        p.condition_variables,
                        p.condition_values
                    )?;
                }
            }
        }
    }
    if replay {
        report.finish(&table);
        return Ok(());
    }
    for kind in ["DataBase", "CDataBase", "SysDataBase"] {
        let get = |ext: &str| {
            data.read(&format!("BasicData/{kind}.{ext}"))
                .unwrap_or_else(|| panic!("Missing {kind}.{ext}"))
        };
        let db = WolfDatabase::from_bytes(&get("project"), &get("dat")).expect("database");
        for (ti, t) in db.types.iter().enumerate() {
            if flow {
                let fields: Vec<_> = t.fields.iter().map(|f| f.name.as_str()).collect();
                writeln!(w, "fields\t{kind}\t{ti}\t{fields:?}")?;
            }
            writeln!(
                w,
                "type\t{kind}\t{ti}\t{:?}\t{}\t{}",
                t.name.as_str(),
                t.fields.len(),
                t.data.len()
            )?;
            for (ri, row) in t.data.iter().enumerate() {
                let strings: Vec<_> = row.string_values.iter().map(|v| v.as_str()).collect();
                writeln!(w, "row\t{ri}\t{:?}\t{:?}", row.name.as_str(), strings)?;
                if flow {
                    let nums: Vec<_> = t
                        .fields
                        .iter()
                        .enumerate()
                        .filter_map(|(i, f)| row.get_int(f).map(|n| [i as i64, i64::from(n)]))
                        .collect();
                    writeln!(w, "numeric\t{ri}\t{nums:?}")?;
                }
            }
        }
    }
    w.flush()
}
