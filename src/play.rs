use rodio::mixer::MixerSource;
use std::{
    collections::VecDeque,
    fs,
    path::Path,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};
use wolf_core::{
    InputSnapshot, KeyDevice, KeyInput, MouseReadMode, MouseState, SeededRandom, SystemLanguage,
    dik_code,
};
use wolf_host::{
    AssetLoader, DiskGameFolder, EngineHost, EntryKey, InstantClock, Tap, open_dir_files,
};

#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub pos: Option<(i32, i32)>,
    pub held: u32,
    pub wheel: i32,
}
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const OK: u32 = 16;
pub const BACK: u32 = 32;
pub const SUB: u32 = 64;
pub const TAP: u32 = 128;
pub const RIGHT_CLICK: u32 = 256;

pub struct Player {
    pub host: EngineHost,
    pub fps: u32,
    pub input: Controls,
    last: Option<(i32, i32)>,
    // Persistent mouse contact is separate from tap pulses and controller keys.
    // Anchor it to the original button so slight finger drift cannot switch skills.
    mouse_down: Option<(i32, i32)>,
    album_back: bool,
    wheel_lists: Vec<Vec<i32>>,
    pending_turn: Option<(i32, u8)>,
    pressed: u32,
    queue: VecDeque<(u32, Option<(i32, i32)>)>,
}
impl Player {
    pub fn new(bundle: &Path, docs: &Path) -> Result<(Self, MixerSource), String> {
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(3)
            .stack_size(3 * 1024 * 1024)
            .build_global();
        let files = crate::picture_paths::with_picture_paths(open_dir_files(&bundle.join("Data")));
        if !wolf_host::has_game_dat(files.as_ref()) {
            return Err("没有找到游戏数据，请重新安装完整的应用。".into());
        }
        let mut loaded = AssetLoader::load_from(Some(files.clone()));
        // The bitmap art is predominantly line work. Respect explicit
        // nearest-neighbour sprites but sample stretched pictures smoothly.
        loaded.system_info.picture_bilinear = true;
        if !loaded.title.contains("妹相随") {
            return Err(format!("无法载入这份游戏数据。{}", loaded.title));
        }
        let fps = loaded.fps.clamp(1, 120);
        eprintln!(
            "{} / {} × {} @ {} FPS / fallback: {:?} / fonts {:?}",
            loaded.title,
            loaded.resolution_width,
            loaded.resolution_height,
            fps,
            loaded.synthetic,
            loaded.fonts.names
        );
        let mut host = EngineHost::new(loaded);
        let mut fonts: Vec<_> = fs::read_dir(bundle)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ttf")))
            .collect();
        fonts.sort();
        host.add_game_fonts(fonts.into_iter().filter_map(|p| fs::read(p).ok()));
        crate::saves::initialize(bundle, docs)
            .map_err(|e| format!("无法初始化存档。{e}"))?;
        host.set_game_folder(Rc::new(DiskGameFolder::with_data(
            docs,
            Some(files.clone()),
        )));
        host.set_clock(Rc::new(InstantClock::new()));
        host.set_system_language(SystemLanguage::from_locale_name("zh-CN"));
        host.set_warning_sink(Box::new(|msg| eprintln!("Game: {msg}")));
        host.use_game_step_unit();
        host.tap_assist = true;
        host.touch_navigation = true;
        host.probe_taps = true;
        host.interactive_text_input = true;
        host.use_high_res_ui();
        host.set_texture_budget(Some(192 * 1024 * 1024));
        host.set_window_active(true);
        host.events.world.set_random(SeededRandom::new(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64,
        ));
        let (audio, mix) = crate::audio::new(files);
        host.set_audio(audio);
        // Only the save/load list reads the wheel. Derive its row sprites
        // from that reader's own picture hit-tests instead of screen bounds.
        let table = &host.events.world.common_events;
        let mut wheel_lists = Vec::new();
        for id in 0..table.len() as u32 {
            let Some(event) = table.get(id) else { continue };
            if !event.commands.iter().any(|c| {
                c.command_type == 123
                    && matches!(
                        KeyInput::decode(&c.int_args, |v| v).map(|k| k.device),
                        Some(KeyDevice::Mouse {
                            mode: MouseReadMode::Wheel
                        })
                    )
            }) {
                continue;
            }
            let mut ids: Vec<_> = event
                .commands
                .iter()
                .filter_map(|cmd| match cmd.int_args.as_slice() {
                    [_, 0x4000, id, 8] if cmd.command_type == 124 => Some(*id),
                    _ => None,
                })
                .collect();
            ids.sort_unstable();
            ids.dedup();
            if ids.len() >= 2 {
                wheel_lists.push(ids);
            }
        }
        Ok((
            Self {
                host,
                fps,
                input: Default::default(),
                last: None,
                mouse_down: None,
                album_back: false,
                wheel_lists,
                pending_turn: None,
                pressed: 0,
                queue: VecDeque::new(),
            },
            mix,
        ))
    }
    pub fn clear(&mut self) {
        self.queue.clear();
        self.input = Controls::default();
        self.last = None;
        self.mouse_down = None;
        self.pending_turn = None;
        self.album_back = false;
        self.pressed = 0;
        self.host.input = InputSnapshot::NONE;
    }
    pub fn hold(&mut self, mask: u32) {
        self.pressed |= mask & !self.input.held;
        self.input.held = mask;
    }
    pub fn hold_mouse(&mut self, x: i32, y: i32) {
        self.mouse_down = if (0..1024).contains(&x) && (0..576).contains(&y) {
            self.input.pos = Some((x, y));
            self.input.pos
        } else {
            None
        };
    }
    /// Event 510 shows these pictures on the album index. Opening a memory
    /// hides them without necessarily removing the picture slots.
    pub fn album_exit_visible(&self) -> bool {
        let pictures = &self.host.events.world.pictures;
        pictures.get(10100).is_some_and(|label| {
            label.look.opacity > 0
                && matches!(&label.source, wolf_core::PictureSource::Text(t)
                    if t.lines.first().is_some_and(|l| l.text.starts_with("EXIT ")))
        }) && pictures.get(10101).is_some_and(|bar| bar.look.opacity > 0)
    }
    pub fn hold_album_back(&mut self, active: bool) {
        self.album_back = active && self.album_exit_visible();
    }
    pub fn page_list_visible(&self) -> bool {
        let events = &self.host.events;
        self.wheel_lists.iter().any(|rows| {
            rows.iter().all(|&id| {
                events
                    .world
                    .pictures
                    .get(id)
                    .is_some_and(|row| row.look.opacity > 0)
            })
        }) && events.shown_message().is_none()
            && events.shown_choices().is_none()
    }
    pub fn reset(&mut self) {
        self.clear();
        self.host.should_exit = false;
        self.host.soft_reset();
    }
    /// A button is held across two ticks even on a display faster than the game.
    /// Pointing is delivered before a click so the menu can update its focus.
    pub fn pulse(&mut self, mask: u32) {
        if self.queue.len() > 20 {
            return;
        }
        let pos = if mask & (TAP | RIGHT_CLICK) != 0 {
            self.input.pos
        } else {
            None
        };
        if pos.is_some() {
            self.queue.push_back((0, pos));
        }
        self.queue
            .extend([(mask, pos), (mask, pos), (0, pos), (0, None)]);
    }
    pub fn answer(&mut self, value: Option<String>) {
        if let Some(s) = value {
            let len = self
                .host
                .text_entry
                .as_ref()
                .map_or(0, |e| e.text().chars().count());
            self.host.text_entry_key(EntryKey::End);
            for _ in 0..len {
                self.host.text_entry_key(EntryKey::Backspace)
            }
            self.host.text_entry_key(EntryKey::Text(s));
            self.host.text_entry_key(EntryKey::Submit);
        } else {
            self.host.text_entry_key(EntryKey::Cancel)
        }
    }
    pub fn step(&mut self) {
        let (press, locked) = self.queue.pop_front().unwrap_or_default();
        // Stop on the first frame outside the index, even if the finger is
        // still down. Don't pass a repeated cancel on to the next menu.
        if self.album_back && !self.album_exit_visible() {
            self.album_back = false;
        }
        let mask = press
            | self.input.held
            | std::mem::take(&mut self.pressed)
            | if self.album_back { BACK } else { 0 };
        let has = |b| mask & b != 0;
        let pos = self.mouse_down.or(locked).or(self.input.pos);
        let (x, y) = pos.unwrap_or((-1, -1));
        let (px, py) = self.last.unwrap_or((x, y));
        // A gesture or the leading edge of an arrow sends a single notch.
        // Never carry a turn into a confirmation window or a new scene.
        let swipe = std::mem::take(&mut self.input.wheel).signum();
        let arrow = i32::from(has(UP) && !self.host.input.up)
            - i32::from(has(DOWN) && !self.host.input.down);
        let request = if swipe != 0 { swipe } else { arrow };
        if request != 0 {
            self.pending_turn = Some((request, 15));
        }
        if self.pending_turn.is_some()
            && (self.mouse_down.is_some()
                || has(TAP | OK | BACK | RIGHT_CLICK)
                || !self.page_list_visible())
        {
            self.pending_turn = None;
        }
        // Hover previews and page animations can yield before command 123.
        // Keep the notch briefly, only until the script actually reads it.
        let wheel = self.pending_turn.map_or(0, |(direction, _)| direction);
        let mouse = MouseState {
            x,
            y,
            dx: x - px,
            dy: y - py,
            left: self.mouse_down.is_some() || has(TAP),
            right: has(RIGHT_CLICK),
            middle: false,
            wheel,
            inside: pos.is_some(),
        };
        let mut input = InputSnapshot {
            up: has(UP),
            down: has(DOWN),
            left: has(LEFT),
            right: has(RIGHT),
            action: has(OK),
            cancel: has(BACK),
            sub: has(SUB),
            mouse,
            ..InputSnapshot::NONE
        };
        for (flag, k) in [
            (UP, "ArrowUp"),
            (DOWN, "ArrowDown"),
            (LEFT, "ArrowLeft"),
            (RIGHT, "ArrowRight"),
            (OK, "KeyZ"),
            (BACK, "KeyX"),
            (SUB, "KeyC"),
        ] {
            if has(flag)
                && let Some(code) = dik_code(k)
            {
                input.keys.set(code, true);
            }
        }
        if mouse.left && !self.host.input.mouse.left {
            self.host.assist_tap(Tap::One((x, y)));
        }
        if mouse.right && !self.host.input.mouse.right {
            self.host.assist_tap(Tap::Two);
        }
        self.last = pos;
        self.host.input = input;
        self.host.events.world.wheel_polled = false;
        self.host.step();
        if let Some((direction, ttl)) = self.pending_turn {
            self.pending_turn = if self.host.events.world.wheel_polled || ttl <= 1 {
                None
            } else {
                Some((direction, ttl - 1))
            };
        }
    }
    pub fn frame(&mut self) -> &wolf_render::FrameBuffer {
        self.host.render();
        self.host.shown_frame()
    }
}
