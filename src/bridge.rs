//! The game stays on one dedicated thread, UIKit receives immutable buffers,
//! Audio Queue pulls from its own mixer, and commands are ordered over a FIFO.
use crate::{play::Player, saves};
use rodio::mixer::MixerSource;
use std::{
    collections::VecDeque,
    ffi::{CStr, c_char, c_void},
    path::PathBuf,
    ptr,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};
use wolf_host::MemoryPressureLevel;

enum Cmd {
    Input(i32, i32, i32),
    Text(Option<String>),
    Import(PathBuf),
    Reconnect,
}
struct Image {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    album_exit: bool,
    page_list: bool,
}
static BUS: OnceLock<Sender<Cmd>> = OnceLock::new();
static FRAME: Mutex<Option<Arc<Image>>> = Mutex::new(None);
static MIX: Mutex<Option<MixerSource>> = Mutex::new(None);
static NOTES: Mutex<VecDeque<(i32, String)>> = Mutex::new(VecDeque::new());
static VOLUME: AtomicU32 = AtomicU32::new(80);
fn note(n: i32, s: impl Into<String>) {
    NOTES.lock().unwrap().push_back((n, s.into()));
}
fn send(cmd: Cmd) {
    if let Some(bus) = BUS.get() {
        let _ = bus.send(cmd);
    }
}
fn ctext(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // All calls originate from UTF8String in the app, copied before the call returns.
    unsafe { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

#[unsafe(no_mangle)]
pub extern "C" fn mx_start(bundle: *const c_char, docs: *const c_char, scale: i32) {
    let (tx, rx) = channel();
    // A discarded scene may reconnect without a new process. Keep the
    // session, repaint even a static menu, and replay an outstanding prompt.
    if BUS.set(tx).is_err() {
        send(Cmd::Reconnect);
        return;
    }
    let dir = PathBuf::from(ctext(bundle));
    let docs = PathBuf::from(ctext(docs));
    if thread::Builder::new()
        .name("MXS".into())
        .stack_size(12 * 1024 * 1024)
        .spawn(move || {
            if let Err(e) = run(rx, dir, docs, scale) {
                note(-1, e)
            }
        })
        .is_err()
    {
        note(-1, "无法启动游戏线程。")
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn mx_input(op: i32, a: i32, b: i32) {
    if op == 10 {
        VOLUME.store(a.clamp(0, 100) as u32, Ordering::Relaxed);
        return;
    }
    send(Cmd::Input(op, a, b));
}
#[unsafe(no_mangle)]
pub extern "C" fn mx_file(path: *const c_char) {
    send(Cmd::Import(PathBuf::from(ctext(path))))
}
#[unsafe(no_mangle)]
pub extern "C" fn mx_answer(answer: *const c_char) {
    send(Cmd::Text((!answer.is_null()).then(|| ctext(answer))))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mx_note(buf: *mut u8, size: usize) -> i32 {
    if buf.is_null() || size == 0 {
        return 0;
    }
    let Ok(mut q) = NOTES.try_lock() else {
        return 0;
    };
    let Some((n, s)) = q.pop_front() else {
        return 0;
    };
    let mut len = s.len().min(size - 1);
    while !s.is_char_boundary(len) {
        len -= 1
    }
    // The caller supplies a writable size-byte C buffer.
    unsafe {
        ptr::copy_nonoverlapping(s.as_ptr(), buf, len);
        *buf.add(len) = 0;
    }
    n
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mx_frame(
    w: *mut u32,
    h: *mut u32,
    token: *mut *const c_void,
) -> *const u8 {
    let Ok(mut slot) = FRAME.try_lock() else {
        return ptr::null();
    };
    let Some(f) = slot.take() else {
        return ptr::null();
    };
    let data = f.rgba.as_ptr();
    // CGDataProvider invokes mx_release once for this retained frame.
    unsafe {
        *w = f.width;
        *h = f.height;
        *token = Arc::into_raw(f).cast();
    }
    data
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mx_album_exit(token: *const c_void) -> i32 {
    // Only a live frame token from mx_frame is passed, before mx_release.
    unsafe { token.cast::<Image>().as_ref() }.is_some_and(|f| f.album_exit) as i32
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mx_page_list(token: *const c_void) -> i32 {
    unsafe { token.cast::<Image>().as_ref() }.is_some_and(|f| f.page_list) as i32
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mx_release(f: *const c_void) {
    if !f.is_null() {
        unsafe {
            drop(Arc::from_raw(f.cast::<Image>()));
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mx_sound(samples: *mut f32, n: usize) {
    if samples.is_null() {
        return;
    }
    // AudioQueue owns the buffer exclusively for the duration of its callback.
    let samples = unsafe { std::slice::from_raw_parts_mut(samples, n) };
    let volume = VOLUME.load(Ordering::Relaxed) as f32 / 100.;
    if let Ok(mut g) = MIX.try_lock()
        && let Some(mix) = g.as_mut()
    {
        for v in samples {
            let a = mix.next().unwrap_or(0.) * volume;
            *v = if a.abs() < 0.86 {
                a
            } else {
                a.signum() * (1. - 0.14 / (1. + (a.abs() - 0.86) / 0.14))
            };
        }
    } else {
        samples.fill(0.)
    }
}

struct Game {
    player: Player,
    docs: PathBuf,
    paused: bool,
    editing: bool,
    last: Option<Arc<Image>>,
    render: bool,
}
impl Game {
    fn command(&mut self, cmd: Cmd) {
        let p = &mut self.player;
        match cmd {
            Cmd::Reconnect => {
                self.last = None;
                self.render = true;
                p.clear();
                FRAME.lock().unwrap().take();
                NOTES.lock().unwrap().clear();
                note(1, "");
                if let Some(entry) = p.host.text_entry.as_ref() {
                    self.editing = true;
                    note(
                        if entry.is_cancellable() { 2 } else { 6 },
                        entry.text().to_owned(),
                    );
                }
            }
            Cmd::Text(v) => {
                p.answer(v);
                self.editing = false;
            }
            Cmd::Import(path) => match saves::import_zip(&self.docs, &path, &p.host) {
                Ok(n) => {
                    p.reset();
                    self.render = true;
                    note(
                        5,
                        format!("已导入 {n} 个栏位。如有原存档，其备份位于「文件」中的 Backups 文件夹。"),
                    )
                }
                Err(e) => note(4, format!("未能导入存档。{e}")),
            },
            Cmd::Input(op, a, b) => match op {
                1 => {
                    p.input.pos = if a >= 0 && b >= 0 {
                        Some((a.min(1023), b.min(575)))
                    } else {
                        None
                    }
                }
                2 => p.pulse(a as u32),
                3 => p.hold(a as u32),
                4 => {
                    self.paused = a != 0;
                    p.clear();
                    p.host.set_window_active(!self.paused);
                }
                5 => {
                    self.editing = false;
                    p.reset();
                    self.render = true;
                }
                6 => {
                    p.host.set_ui_scale(a.clamp(1, 3) as u32);
                    self.render = true;
                }
                7 => {
                    p.host.trim_memory(MemoryPressureLevel::Critical);
                }
                8 => match saves::export_zip(&self.docs, "Save") {
                    Ok(path) => note(3, path.to_string_lossy()),
                    Err(e) => note(4, format!("未能导出存档。{e}")),
                },
                9 => p.clear(),
                11 if !self.paused && !self.editing && p.page_list_visible() => {
                    p.input.wheel = a.signum()
                }
                // Positive coordinates start one continuous left press.
                // Release is allowed even when paused, but never queue presses
                // behind a settings sheet, text prompt or inactive window.
                13 if !self.paused && !self.editing => p.hold_mouse(a, b),
                13 => p.hold_mouse(-1, -1),
                14 => p.hold_album_back(a != 0 && !self.paused && !self.editing),
                _ => {}
            },
        }
    }
    fn draw(&mut self) {
        if FRAME.lock().unwrap().is_some() {
            return;
        }
        let album_exit = self.player.album_exit_visible();
        let page_list = self.player.page_list_visible();
        let f = self.player.frame();
        if f.width == 0 || f.height == 0 {
            return;
        }
        let data: &[u8] = bytemuck::cast_slice(&f.pixels);
        self.render = false;
        if self.last.as_ref().is_some_and(|im| {
            im.width == f.width
                && im.height == f.height
                && im.album_exit == album_exit
                && im.page_list == page_list
                && im.rgba == data
        }) {
            return;
        }
        let next = Arc::new(Image {
            width: f.width,
            height: f.height,
            rgba: data.to_vec(),
            album_exit,
            page_list,
        });
        self.last = Some(next.clone());
        *FRAME.lock().unwrap() = Some(next);
    }
}
fn run(rx: Receiver<Cmd>, bundle: PathBuf, docs: PathBuf, scale: i32) -> Result<(), String> {
    let (mut player, mixer) = Player::new(&bundle, &docs)?;
    if player.host.resolution() != (1024, 576) {
        return Err("游戏分辨率与此安装包不匹配。".to_string());
    }
    *MIX.lock().unwrap() = Some(mixer);
    player.host.set_ui_scale(scale.clamp(1, 3) as u32);
    let step = Duration::from_nanos(1_000_000_000 / player.fps as u64);
    let mut g = Game {
        player,
        docs,
        paused: false,
        editing: false,
        last: None,
        render: true,
    };
    let mut due = Instant::now();
    note(1, "");
    loop {
        while let Ok(c) = rx.try_recv() {
            g.command(c);
        }
        if g.paused || g.editing {
            if g.render {
                g.draw();
            }
            match rx.recv() {
                Ok(c) => g.command(c),
                Err(_) => break,
            }
            due = Instant::now();
            continue;
        }
        let now = Instant::now();
        if due > now {
            match rx.recv_timeout(due - now) {
                Ok(c) => g.command(c),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                _ => {}
            }
            continue;
        }
        let mut ticks = 0;
        while due <= now && ticks < 4 {
            g.player.step();
            ticks += 1;
            due += step;
            if g.player.host.should_exit {
                g.player.reset();
                break;
            }
            if let Some(entry) = g.player.host.text_entry.as_ref() {
                g.editing = true;
                note(
                    if entry.is_cancellable() { 2 } else { 6 },
                    entry.text().to_owned(),
                );
                break;
            }
        }
        if due <= now {
            due = now + step
        }
        g.draw();
    }
    Ok(())
}
