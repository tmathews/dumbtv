//! A TV home screen with nothing in it: the TV's inputs, the sleep timer, then Settings.
//!
//! The whole app is this NativeActivity; there is no Java. Everything runs on
//! the activity's main thread: Android calls the callbacks below, key events
//! arrive through the main looper, and every change redraws the window in
//! software (no GL), white text on black.
//!
//! Switching inputs is not done here. The launcher asks the system TV app
//! (Sony's com.sony.dtv.tvx) to show an input by sending it a channel URI,
//! the same thing the stock launcher does.

use std::collections::HashMap;
use std::ffi::{CStr, c_int, c_long, c_void};
use std::ptr::null_mut;

use jni_sys::{JNIEnv, jobject};
use ndk_sys as ndk;

const FONT: &str = "/system/fonts/Roboto-Regular.ttf";
const TEXT_PX: f32 = 64.0; // at 1080 lines; scaled to the window height
const LINE_HEIGHT: f32 = 1.8; // times TEXT_PX
const LABEL_SIZE: f32 = 0.45; // the input's label under its name, times TEXT_PX
const LABEL_LEVEL: f32 = 0.6; // and its brightness, times the name's
const LEFT: f32 = 0.12; // fraction of the window width
const DIM: u32 = 80; // brightness of unselected rows, out of 255
const SUBMENU_LEFT: f32 = 0.5; // fraction of the window width
const PARENT: u32 = 160; // brightness of the input whose submenu is open

// android/keycodes.h, android/input.h, android/native_window.h
const KEY_BACK: i32 = 4;
const KEY_DPAD_UP: i32 = 19;
const KEY_DPAD_DOWN: i32 = 20;
const KEY_DPAD_LEFT: i32 = 21;
const KEY_DPAD_RIGHT: i32 = 22;
const KEY_DPAD_CENTER: i32 = 23;
const KEY_ENTER: i32 = 66;
const KEY_NUMPAD_ENTER: i32 = 160;
const KEY_ACTION_DOWN: i32 = 0;
const INPUT_EVENT_TYPE_KEY: i32 = 1;
const WINDOW_FORMAT_RGBX_8888: i32 = 2;
const LOOPER_EVENT_INPUT: i32 = 1;

// While on screen, the inputs are re-read once a second. There's no native
// callback for input changes, and two things need it: cables being plugged
// in or out, and the TV registering its HDMI and video inputs a few seconds
// into boot, after the home screen is already up.

/// Right on an input opens these, Sony's own settings panels. They read and
/// change whatever input is showing, so the launcher switches to the input
/// first and opens the panel PANEL_DELAY_MS later. Started together
/// (startActivities), the panel opens on the old input and the TV app only
/// switches once it closes; switching takes it about half a second.
const SUBMENU: [(&str, &CStr); 3] = [
    ("Picture", c"com.sony.dtv.base.picturesettings"),
    ("Sound", c"com.sony.dtv.base.soundsettings"),
    ("Screen", c"com.sony.dtv.base.screensettings"),
];
const PANEL_DELAY_MS: c_long = 1000;

#[derive(PartialEq)]
enum Action {
    Input { id: String, passthrough: bool },
    SleepTimer,
    Settings,
}

#[derive(PartialEq)]
struct Item {
    name: String,          // "HDMI 1"
    label: Option<String>, // the label set in Settings, drawn small under the name
    action: Action,
    connected: Option<bool>, // a filled circle, an empty one, or none if the input can't tell
}

struct Launcher {
    activity: *mut ndk::ANativeActivity,
    window: *mut ndk::ANativeWindow,
    queue: *mut ndk::AInputQueue,
    items: Vec<Item>,
    selected: usize,
    moved: bool,            // has the selection ever been moved by hand
    submenu: Option<usize>, // the selected SUBMENU row, while it's open
    timer: c_int,
    panel: Option<(&'static CStr, c_int)>, // a panel to open, and its one-shot timer

    font: Option<fontdue::Font>,
    glyphs: HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>,
}

/// Calls a JNI function through the env's function table.
macro_rules! jni {
    ($env:expr, $f:ident $(, $arg:expr)*) => {
        ((**$env).$f.unwrap())($env $(, $arg)*)
    };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ANativeActivity_onCreate(
    activity: *mut ndk::ANativeActivity,
    _saved_state: *mut c_void,
    _saved_state_size: usize,
) {
    let font = std::fs::read(FONT)
        .ok()
        .and_then(|bytes| fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok());
    if font.is_none() {
        log(&format!("cannot load {FONT}"));
    }
    let launcher = Box::new(Launcher {
        activity,
        window: null_mut(),
        queue: null_mut(),
        items: Vec::new(),
        selected: 0,
        moved: false,
        submenu: None,
        timer: -1,
        panel: None,
        font,
        glyphs: HashMap::new(),
    });
    unsafe {
        (*activity).instance = Box::into_raw(launcher).cast();
        let cb = &mut *(*activity).callbacks;
        cb.onResume = Some(on_resume);
        cb.onPause = Some(on_pause);
        cb.onDestroy = Some(on_destroy);
        cb.onNativeWindowCreated = Some(on_window_created);
        cb.onNativeWindowResized = Some(on_window_changed);
        cb.onNativeWindowRedrawNeeded = Some(on_window_changed);
        cb.onNativeWindowDestroyed = Some(on_window_destroyed);
        cb.onInputQueueCreated = Some(on_queue_created);
        cb.onInputQueueDestroyed = Some(on_queue_destroyed);
    }
}

unsafe fn launcher<'a>(activity: *mut ndk::ANativeActivity) -> &'a mut Launcher {
    unsafe { &mut *(*activity).instance.cast::<Launcher>() }
}

unsafe extern "C" fn on_resume(activity: *mut ndk::ANativeActivity) {
    unsafe {
        let l = launcher(activity);
        // Back home before a panel opened: the user has moved on.
        if let Some((_, mut fd)) = l.panel.take() {
            remove_timer(&mut fd);
        }
        if l.submenu.take().is_some() {
            l.draw();
        }
        l.reload();
        if l.timer < 0 {
            l.timer = add_timer(activity, [1, 0], [1, 0], on_timer);
        }
    }
}

unsafe extern "C" fn on_pause(activity: *mut ndk::ANativeActivity) {
    unsafe { remove_timer(&mut launcher(activity).timer) };
}

unsafe extern "C" fn on_destroy(activity: *mut ndk::ANativeActivity) {
    unsafe {
        let l = launcher(activity);
        remove_timer(&mut l.timer);
        if let Some((_, mut fd)) = l.panel.take() {
            remove_timer(&mut fd);
        }
        drop(Box::from_raw((*activity).instance.cast::<Launcher>()));
        (*activity).instance = null_mut();
    }
}

unsafe extern "C" fn on_window_created(
    activity: *mut ndk::ANativeActivity,
    window: *mut ndk::ANativeWindow,
) {
    let l = unsafe { launcher(activity) };
    l.window = window;
    unsafe { ndk::ANativeWindow_setBuffersGeometry(window, 0, 0, WINDOW_FORMAT_RGBX_8888) };
    l.draw();
}

unsafe extern "C" fn on_window_changed(
    activity: *mut ndk::ANativeActivity,
    _window: *mut ndk::ANativeWindow,
) {
    unsafe { launcher(activity) }.draw();
}

unsafe extern "C" fn on_window_destroyed(
    activity: *mut ndk::ANativeActivity,
    _window: *mut ndk::ANativeWindow,
) {
    unsafe { launcher(activity) }.window = null_mut();
}

unsafe extern "C" fn on_queue_created(
    activity: *mut ndk::ANativeActivity,
    queue: *mut ndk::AInputQueue,
) {
    unsafe {
        launcher(activity).queue = queue;
        ndk::AInputQueue_attachLooper(
            queue,
            ndk::ALooper_forThread(),
            1,
            Some(on_input),
            activity.cast(),
        );
    }
}

unsafe extern "C" fn on_queue_destroyed(
    activity: *mut ndk::ANativeActivity,
    queue: *mut ndk::AInputQueue,
) {
    unsafe {
        ndk::AInputQueue_detachLooper(queue);
        launcher(activity).queue = null_mut();
    }
}

/// Main-looper callback: drains the input queue.
unsafe extern "C" fn on_input(_fd: c_int, _events: c_int, data: *mut c_void) -> c_int {
    let l = unsafe { launcher(data.cast()) };
    let mut event = null_mut();
    while !l.queue.is_null() && unsafe { ndk::AInputQueue_getEvent(l.queue, &mut event) } >= 0 {
        if unsafe { ndk::AInputQueue_preDispatchEvent(l.queue, event) } != 0 {
            continue;
        }
        let handled = unsafe { l.key(event) };
        unsafe { ndk::AInputQueue_finishEvent(l.queue, event, handled as c_int) };
    }
    1
}

/// A timerfd on the main looper that fires after `after` and then every
/// `every` ({0, 0}: once), as {seconds, nanoseconds}. -1 if it can't be made.
unsafe fn add_timer(
    activity: *mut ndk::ANativeActivity,
    after: [c_long; 2],
    every: [c_long; 2],
    callback: unsafe extern "C" fn(c_int, c_int, *mut c_void) -> c_int,
) -> c_int {
    unsafe extern "C" {
        fn timerfd_create(clock: c_int, flags: c_int) -> c_int;
        fn timerfd_settime(
            fd: c_int,
            flags: c_int,
            new: *const [c_long; 4],
            old: *mut [c_long; 4],
        ) -> c_int;
    }
    const CLOCK_MONOTONIC: c_int = 1;
    const TFD_CLOEXEC: c_int = 0o2000000;
    const TFD_NONBLOCK: c_int = 0o4000;
    // struct itimerspec { timespec it_interval, it_value }
    let spec: [c_long; 4] = [every[0], every[1], after[0], after[1]];
    unsafe {
        let mut fd = timerfd_create(CLOCK_MONOTONIC, TFD_CLOEXEC | TFD_NONBLOCK);
        if fd < 0 || timerfd_settime(fd, 0, &spec, null_mut()) != 0 {
            log("timerfd failed");
            remove_timer(&mut fd);
            return -1;
        }
        ndk::ALooper_addFd(
            ndk::ALooper_forThread(),
            fd,
            2,
            LOOPER_EVENT_INPUT,
            Some(callback),
            activity.cast(),
        );
        fd
    }
}

unsafe fn remove_timer(fd: &mut c_int) {
    unsafe extern "C" {
        fn close(fd: c_int) -> c_int;
    }
    if *fd >= 0 {
        unsafe {
            ndk::ALooper_removeFd(ndk::ALooper_forThread(), *fd);
            close(*fd);
        }
        *fd = -1;
    }
}

/// Every second while resumed: inputs plugged in or registered late.
unsafe extern "C" fn on_timer(fd: c_int, _events: c_int, data: *mut c_void) -> c_int {
    unsafe extern "C" {
        fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    }
    let mut expirations = 0u64;
    unsafe { read(fd, (&raw mut expirations).cast(), 8) };
    unsafe { launcher(data.cast()) }.reload();
    1
}

/// Once, after an input switch: opens the panel the switch was for.
unsafe extern "C" fn on_panel(_fd: c_int, _events: c_int, data: *mut c_void) -> c_int {
    let l = unsafe { launcher(data.cast()) };
    if let Some((action, mut fd)) = l.panel.take() {
        unsafe {
            remove_timer(&mut fd);
            l.start_from(true, |env| new_intent(env, action, null_mut()));
        }
    }
    1
}

impl Launcher {
    /// Re-reads the inputs, redrawing only if something changed. Once the
    /// selection has been moved it stays on the same item even if rows appear
    /// above it; until then it stays on the first row.
    fn reload(&mut self) {
        let items = unsafe { load_items(self.activity) };
        if items == self.items {
            return;
        }
        let current = self
            .items
            .get(self.selected)
            .filter(|_| self.moved)
            .map(|item| &item.action);
        let selected = items.iter().position(|item| Some(&item.action) == current);
        if selected.is_none() {
            self.submenu = None;
        }
        self.selected = selected.unwrap_or(0);
        self.items = items;
        self.draw();
    }

    /// Returns whether the key was ours. Anything else (volume, the remote's
    /// Input and Home buttons, ...) goes back to the system.
    unsafe fn key(&mut self, event: *const ndk::AInputEvent) -> bool {
        if unsafe { ndk::AInputEvent_getType(event) } != INPUT_EVENT_TYPE_KEY {
            return false;
        }
        let down = unsafe { ndk::AKeyEvent_getAction(event) } == KEY_ACTION_DOWN;
        let first = unsafe { ndk::AKeyEvent_getRepeatCount(event) } == 0;
        match unsafe { ndk::AKeyEvent_getKeyCode(event) } {
            KEY_DPAD_UP if down => self.step(-1),
            KEY_DPAD_DOWN if down => self.step(1),
            KEY_DPAD_RIGHT if down && first && self.submenu.is_none() => {
                if matches!(self.items[self.selected].action, Action::Input { .. }) {
                    self.submenu = Some(0);
                    self.draw();
                }
            }
            KEY_DPAD_LEFT | KEY_BACK if down && self.submenu.is_some() => {
                self.submenu = None;
                self.draw();
            }
            KEY_DPAD_CENTER | KEY_ENTER | KEY_NUMPAD_ENTER if down && first => unsafe {
                self.open()
            },
            // Swallowed: a home screen has nowhere to go back to.
            KEY_DPAD_UP | KEY_DPAD_DOWN | KEY_DPAD_CENTER | KEY_ENTER | KEY_NUMPAD_ENTER
            | KEY_DPAD_LEFT | KEY_DPAD_RIGHT | KEY_BACK => {}
            _ => return false,
        }
        true
    }

    /// Moves the selection in the submenu if it's open, else in the list.
    fn step(&mut self, by: isize) {
        match &mut self.submenu {
            Some(row) => *row = row.saturating_add_signed(by).min(SUBMENU.len() - 1),
            None => {
                self.selected = self
                    .selected
                    .saturating_add_signed(by)
                    .min(self.items.len() - 1);
                self.moved = true;
            }
        }
        self.draw();
    }

    unsafe fn open(&mut self) {
        let (id, passthrough) = match &self.items[self.selected].action {
            Action::Input { id, passthrough } => (id.clone(), *passthrough),
            Action::SleepTimer => return unsafe { self.sleep_key() },
            Action::Settings => {
                return unsafe {
                    self.start(|env| new_intent(env, c"android.settings.SETTINGS", null_mut()))
                };
            }
        };
        unsafe {
            match self.submenu.map(|row| SUBMENU[row].1) {
                Some(action) => {
                    self.start(|env| input_intent(env, &id, passthrough));
                    let fd = add_timer(
                        self.activity,
                        [PANEL_DELAY_MS / 1000, PANEL_DELAY_MS % 1000 * 1_000_000],
                        [0, 0],
                        on_panel,
                    );
                    if fd >= 0 {
                        self.panel = Some((action, fd));
                    }
                }
                None => self.start(|env| input_intent(env, &id, passthrough)),
            }
        }
    }

    /// What the remote's Sleep button does: a toast with the sleep timer, and
    /// each press while it's up moves to the next time. It's a broadcast to
    /// Sony's timers app, which keeps the timer to itself; nothing else can
    /// read or set it.
    unsafe fn sleep_key(&self) {
        let env = unsafe { (*self.activity).env };
        let ctx = unsafe { (*self.activity).clazz };
        unsafe {
            if jni!(env, PushLocalFrame, 16) != 0 {
                return;
            }
            // Explicit: manifest receivers don't get implicit broadcasts.
            let intent = new_intent(env, c"com.sony.dtv.action.timers.sleeptimer", null_mut());
            let set_class = method(
                env,
                intent,
                c"setClassName",
                c"(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            );
            let receiver = "com.sony.dtv.preferences.sleeptimer.SleepKeyReceiver";
            jni!(
                env,
                CallObjectMethod,
                intent,
                set_class,
                jstring(env, "com.sony.dtv.timers"),
                jstring(env, receiver)
            );
            let send = method(env, ctx, c"sendBroadcast", c"(Landroid/content/Intent;)V");
            jni!(env, CallVoidMethod, ctx, send, intent);
            if jni!(env, ExceptionCheck) != 0 {
                jni!(env, ExceptionDescribe);
                jni!(env, ExceptionClear);
            }
            jni!(env, PopLocalFrame, null_mut());
        }
    }

    /// startActivity() on the intent `intent` builds.
    unsafe fn start(&self, intent: impl FnOnce(*mut JNIEnv) -> jobject) {
        unsafe { self.start_from(false, intent) }
    }

    /// startActivity() on the intent `intent` builds, from the application
    /// rather than the activity if `app`. What the home activity starts goes
    /// back to the home screen when it closes; started by the application,
    /// it goes back to whatever was showing, like the TV app.
    unsafe fn start_from(&self, app: bool, intent: impl FnOnce(*mut JNIEnv) -> jobject) {
        const FLAG_ACTIVITY_NEW_TASK: i32 = 0x1000_0000;
        let env = unsafe { (*self.activity).env };
        let mut ctx = unsafe { (*self.activity).clazz };
        unsafe {
            if jni!(env, PushLocalFrame, 16) != 0 {
                return;
            }
            let intent = intent(env);
            if app {
                let get_app = method(
                    env,
                    ctx,
                    c"getApplicationContext",
                    c"()Landroid/content/Context;",
                );
                ctx = jni!(env, CallObjectMethod, ctx, get_app);
                let add_flags = method(env, intent, c"addFlags", c"(I)Landroid/content/Intent;");
                jni!(
                    env,
                    CallObjectMethod,
                    intent,
                    add_flags,
                    FLAG_ACTIVITY_NEW_TASK
                );
            }
            let start = method(env, ctx, c"startActivity", c"(Landroid/content/Intent;)V");
            jni!(env, CallVoidMethod, ctx, start, intent);
            if jni!(env, ExceptionCheck) != 0 {
                jni!(env, ExceptionDescribe);
                jni!(env, ExceptionClear);
            }
            jni!(env, PopLocalFrame, null_mut());
        }
    }

    fn draw(&mut self) {
        if self.window.is_null() {
            return;
        }
        let mut buffer: ndk::ANativeWindow_Buffer = unsafe { std::mem::zeroed() };
        if unsafe { ndk::ANativeWindow_lock(self.window, &mut buffer, null_mut()) } != 0 {
            return;
        }
        let (width, height, stride) = (
            buffer.width as usize,
            buffer.height as usize,
            buffer.stride as usize,
        );
        let pixels =
            unsafe { std::slice::from_raw_parts_mut(buffer.bits.cast::<u32>(), stride * height) };
        pixels.fill(0xff00_0000);

        let size = TEXT_PX * height as f32 / 1080.0;
        let line = size * LINE_HEIGHT;
        let left = width as f32 * LEFT;
        let small = size * LABEL_SIZE;
        let below = small * 1.6; // a label's baseline under its name's
        let items = std::mem::take(&mut self.items);
        // The selected row's name sits at the middle of the screen and the
        // list moves around it. A row with a label is taller by the label.
        let row = |item: &Item| line + if item.label.is_some() { below } else { 0.0 };
        let mut y = height as f32 / 2.0 - items[..self.selected].iter().map(row).sum::<f32>();
        for (i, item) in items.iter().enumerate() {
            // Each name's cap height is centered on its line.
            let middle = y;
            let baseline = middle + size * 0.35;
            y += row(item);
            if baseline + below < 0.0 || baseline - size > height as f32 {
                continue;
            }
            let level = match (i == self.selected, self.submenu) {
                (true, None) => 255,
                (true, Some(_)) => PARENT,
                (false, _) => DIM,
            };
            if let Some(connected) = item.connected {
                let (r, stroke) = (size * 0.15, size * 0.035);
                let hole = if connected { 0.0 } else { r - stroke };
                circle(
                    pixels,
                    width,
                    height,
                    stride,
                    left - size * 0.55,
                    middle,
                    r,
                    hole,
                    level,
                );
            }
            let end = self.text(
                pixels, width, height, stride, left, baseline, &item.name, size, level,
            );
            // An arrow after the selected input: Right opens its submenu.
            if i == self.selected
                && self.submenu.is_none()
                && matches!(item.action, Action::Input { .. })
            {
                arrow(
                    pixels,
                    width,
                    height,
                    stride,
                    end + size * 0.4,
                    middle,
                    size * 0.32,
                    level,
                );
            }
            if let Some(label) = &item.label {
                let dim = (level as f32 * LABEL_LEVEL) as u32;
                self.text(
                    pixels,
                    width,
                    height,
                    stride,
                    left,
                    baseline + below,
                    label,
                    small,
                    dim,
                );
            }
        }
        self.items = items;
        // The submenu is a second column, its selected row level with the
        // input it belongs to.
        if let Some(selected) = self.submenu {
            let x = width as f32 * SUBMENU_LEFT;
            for (i, (name, ..)) in SUBMENU.iter().enumerate() {
                let baseline =
                    height as f32 / 2.0 + line * (i as f32 - selected as f32) + size * 0.35;
                let level = if i == selected { 255 } else { DIM };
                self.text(
                    pixels, width, height, stride, x, baseline, name, size, level,
                );
            }
        }
        unsafe { ndk::ANativeWindow_unlockAndPost(self.window) };
    }

    /// Draws `text` from `x`, returning where it ends.
    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        pixels: &mut [u32],
        width: usize,
        height: usize,
        stride: usize,
        x: f32,
        baseline: f32,
        text: &str,
        size: f32,
        level: u32,
    ) -> f32 {
        let Some(font) = &self.font else { return x };
        let mut pen = x;
        for ch in text.chars() {
            let (m, coverage) = self
                .glyphs
                .entry((ch, size.to_bits()))
                .or_insert_with(|| font.rasterize(ch, size));
            let gx = pen.round() as i64 + m.xmin as i64;
            let gy = baseline.round() as i64 - m.ymin as i64 - m.height as i64;
            for row in 0..m.height {
                let y = gy + row as i64;
                if y < 0 || y >= height as i64 {
                    continue;
                }
                for col in 0..m.width {
                    let x = gx + col as i64;
                    if x < 0 || x >= width as i64 {
                        continue;
                    }
                    // Gray on black: brightness is coverage times level, and
                    // overlapping glyph edges keep the brighter of the two.
                    let v = coverage[row * m.width + col] as u32 * level / 255;
                    let p = &mut pixels[y as usize * stride + x as usize];
                    if v > *p & 0xff {
                        *p = 0xff00_0000 | v << 16 | v << 8 | v;
                    }
                }
            }
            pen += m.advance_width;
        }
        pen
    }
}

/// An antialiased circle, gray on black like the text: a ring if `hole` (the
/// inner radius) is above zero, else a disc.
#[allow(clippy::too_many_arguments)]
fn circle(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    stride: usize,
    cx: f32,
    cy: f32,
    r: f32,
    hole: f32,
    level: u32,
) {
    let y0 = (cy - r - 1.0).max(0.0) as usize;
    let y1 = ((cy + r + 1.0) as usize).min(height);
    let x0 = (cx - r - 1.0).max(0.0) as usize;
    let x1 = ((cx + r + 1.0) as usize).min(width);
    for y in y0..y1 {
        for x in x0..x1 {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let coverage = (r + 0.5 - d).clamp(0.0, 1.0) - (hole + 0.5 - d).clamp(0.0, 1.0);
            let v = (coverage * level as f32) as u32;
            pixels[y * stride + x] = 0xff00_0000 | v << 16 | v << 8 | v;
        }
    }
}

/// An antialiased solid triangle pointing right, equilateral, `side` tall,
/// its left edge at `x` and centered on `cy`.
#[allow(clippy::too_many_arguments)]
fn arrow(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    stride: usize,
    x: f32,
    cy: f32,
    side: f32,
    level: u32,
) {
    let depth = side * 3f32.sqrt() / 2.0;
    let (top, bottom, tip) = ((x, cy - side / 2.0), (x, cy + side / 2.0), (x + depth, cy));
    // Distance from (px, py) to the line through a and b, positive on the
    // side of `inside`.
    let edge = |a: (f32, f32), b: (f32, f32), inside: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        let sign = if dx * (inside.1 - a.1) - dy * (inside.0 - a.0) > 0.0 {
            1.0
        } else {
            -1.0
        };
        move |px: f32, py: f32| sign * (dx * (py - a.1) - dy * (px - a.0)) / len
    };
    let edges = [
        edge(top, bottom, tip),
        edge(bottom, tip, top),
        edge(tip, top, bottom),
    ];
    let y0 = (cy - side / 2.0 - 1.0).max(0.0) as usize;
    let y1 = ((cy + side / 2.0 + 1.0) as usize).min(height);
    let x0 = (x - 1.0).max(0.0) as usize;
    let x1 = ((x + depth + 1.0) as usize).min(width);
    for py in y0..y1 {
        for px in x0..x1 {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let d = edges
                .iter()
                .map(|e| e(fx, fy))
                .fold(f32::INFINITY, f32::min);
            let v = ((d + 0.5).clamp(0.0, 1.0) * level as f32) as u32;
            if v > 0 {
                pixels[py * stride + px] = 0xff00_0000 | v << 16 | v << 8 | v;
            }
        }
    }
}

/// The TV's hardware inputs in port order, then the sleep timer and Settings.
unsafe fn load_items(activity: *mut ndk::ANativeActivity) -> Vec<Item> {
    let env = unsafe { (*activity).env };
    let ctx = unsafe { (*activity).clazz };
    let mut items = Vec::new();
    unsafe {
        if jni!(env, PushLocalFrame, 128) == 0 {
            items = read_inputs(env, ctx).unwrap_or_default();
            if jni!(env, ExceptionCheck) != 0 {
                jni!(env, ExceptionDescribe);
                jni!(env, ExceptionClear);
            }
            jni!(env, PopLocalFrame, null_mut());
        }
    }
    items.push(Item {
        name: "Sleep Timer".into(),
        label: None,
        action: Action::SleepTimer,
        connected: None,
    });
    items.push(Item {
        name: "Settings".into(),
        label: None,
        action: Action::Settings,
        connected: None,
    });
    items
}

/// TvInputManager.getTvInputList(), keeping only visible hardware inputs.
/// HDMI and video inputs get their connection state from Sony's table when it
/// has them (see sony_connected), else from getInputState(); the tuner has none.
/// Apps can register inputs too (Play Movies does); hardware ones have ids
/// ending in /HW<n>, which is also the order of the ports.
unsafe fn read_inputs(env: *mut JNIEnv, ctx: jobject) -> Option<Vec<Item>> {
    unsafe {
        let get_service = method(
            env,
            ctx,
            c"getSystemService",
            c"(Ljava/lang/String;)Ljava/lang/Object;",
        );
        let manager = jni!(
            env,
            CallObjectMethod,
            ctx,
            get_service,
            jstring(env, "tv_input")
        );
        let manager = checked(env, manager)?;
        let get_list = method(env, manager, c"getTvInputList", c"()Ljava/util/List;");
        let get_state = method(env, manager, c"getInputState", c"(Ljava/lang/String;)I");
        let sony = sony_connected(env, ctx);
        let list = checked(env, jni!(env, CallObjectMethod, manager, get_list))?;
        let size = method(env, list, c"size", c"()I");
        let get = method(env, list, c"get", c"(I)Ljava/lang/Object;");

        let info_class = jni!(env, FindClass, c"android/media/tv/TvInputInfo".as_ptr());
        let mid = |name: &CStr, sig: &CStr| {
            jni!(env, GetMethodID, info_class, name.as_ptr(), sig.as_ptr())
        };
        let get_id = mid(c"getId", c"()Ljava/lang/String;");
        let is_hidden = mid(c"isHidden", c"(Landroid/content/Context;)Z");
        let is_passthrough = mid(c"isPassthroughInput", c"()Z");
        let custom_label = mid(
            c"loadCustomLabel",
            c"(Landroid/content/Context;)Ljava/lang/CharSequence;",
        );
        let label = mid(
            c"loadLabel",
            c"(Landroid/content/Context;)Ljava/lang/CharSequence;",
        );
        checked(env, info_class)?;

        let mut inputs = Vec::new();
        for i in 0..jni!(env, CallIntMethod, list, size) {
            let info = jni!(env, CallObjectMethod, list, get, i);
            let id = string(env, jni!(env, CallObjectMethod, info, get_id));
            let Some(port) = id
                .rsplit_once("/HW")
                .and_then(|(_, n)| n.parse::<u32>().ok())
            else {
                continue;
            };
            if jni!(env, CallBooleanMethod, info, is_hidden, ctx) != 0 {
                continue;
            }
            let passthrough = jni!(env, CallBooleanMethod, info, is_passthrough) != 0;
            let connected = passthrough.then(|| match sony.get(&id) {
                Some(&connected) => connected,
                // INPUT_STATE_CONNECTED, _CONNECTED_STANDBY or _DISCONNECTED (2)
                None => jni!(env, CallIntMethod, manager, get_state, jstring(env, &id)) != 2,
            });
            // loadLabel is the port's own name; the custom label (null if
            // none is set) is the one the user gave it in Settings.
            let name = char_sequence(env, jni!(env, CallObjectMethod, info, label, ctx))
                .unwrap_or_default();
            let label = char_sequence(env, jni!(env, CallObjectMethod, info, custom_label, ctx))
                .filter(|label| !label.is_empty() && *label != name);
            jni!(env, DeleteLocalRef, info);
            checked(env, ctx)?;
            inputs.push((
                port,
                Item {
                    name,
                    label,
                    action: Action::Input { id, passthrough },
                    connected,
                },
            ));
        }
        inputs.sort_by_key(|(port, _)| *port);
        Some(inputs.into_iter().map(|(_, item)| item).collect())
    }
}

/// Input id -> connected, from Sony's external input service. Android's
/// getInputState() says every HDMI port is connected; Sony's own table has
/// the real state: connect_state is 1 while a powered device is plugged in.
/// Empty if the provider isn't there (another TV, or Sony changed it).
unsafe fn sony_connected(env: *mut JNIEnv, ctx: jobject) -> HashMap<String, bool> {
    let mut states = HashMap::new();
    unsafe {
        let get_resolver = method(
            env,
            ctx,
            c"getContentResolver",
            c"()Landroid/content/ContentResolver;",
        );
        let resolver = jni!(env, CallObjectMethod, ctx, get_resolver);
        let uri_class = jni!(env, FindClass, c"android/net/Uri".as_ptr());
        let parse = jni!(
            env,
            GetStaticMethodID,
            uri_class,
            c"parse".as_ptr(),
            c"(Ljava/lang/String;)Landroid/net/Uri;".as_ptr()
        );
        let uri = jni!(
            env,
            CallStaticObjectMethod,
            uri_class,
            parse,
            jstring(
                env,
                "content://com.sony.dtv.tvinput.external.provider/sony_external_input"
            )
        );
        let string_class = jni!(env, FindClass, c"java/lang/String".as_ptr());
        let projection = jni!(env, NewObjectArray, 2, string_class, null_mut());
        jni!(
            env,
            SetObjectArrayElement,
            projection,
            0,
            jstring(env, "input_id")
        );
        jni!(
            env,
            SetObjectArrayElement,
            projection,
            1,
            jstring(env, "connect_state")
        );
        let query = method(
            env,
            resolver,
            c"query",
            c"(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
        );
        let null = null_mut::<c_void>();
        let cursor = jni!(
            env,
            CallObjectMethod,
            resolver,
            query,
            uri,
            projection,
            null,
            null,
            null
        );
        let Some(cursor) = checked(env, cursor) else {
            return states;
        };
        let next = method(env, cursor, c"moveToNext", c"()Z");
        let get_string = method(env, cursor, c"getString", c"(I)Ljava/lang/String;");
        let get_int = method(env, cursor, c"getInt", c"(I)I");
        while jni!(env, CallBooleanMethod, cursor, next) != 0 {
            let id = jni!(env, CallObjectMethod, cursor, get_string, 0);
            let state = jni!(env, CallIntMethod, cursor, get_int, 1);
            states.insert(string(env, id), state == 1);
            jni!(env, DeleteLocalRef, id);
        }
        let close = method(env, cursor, c"close", c"()V");
        jni!(env, CallVoidMethod, cursor, close);
        checked(env, cursor);
    }
    states
}

/// Shows an input in the TV app. Its channel-view filter accepts both: a
/// passthrough URI for HDMI/composite/component, the input's channel list for
/// the tuner (it resumes the last channel watched).
unsafe fn input_intent(env: *mut JNIEnv, id: &str, passthrough: bool) -> jobject {
    unsafe {
        let contract = jni!(env, FindClass, c"android/media/tv/TvContract".as_ptr());
        let build = if passthrough {
            c"buildChannelUriForPassthroughInput"
        } else {
            c"buildChannelsUriForInput"
        };
        let sig = c"(Ljava/lang/String;)Landroid/net/Uri;";
        let mid = jni!(
            env,
            GetStaticMethodID,
            contract,
            build.as_ptr(),
            sig.as_ptr()
        );
        let uri = jni!(env, CallStaticObjectMethod, contract, mid, jstring(env, id));
        new_intent(env, c"android.intent.action.VIEW", uri)
    }
}

unsafe fn new_intent(env: *mut JNIEnv, action: &CStr, uri: jobject) -> jobject {
    unsafe {
        let class = jni!(env, FindClass, c"android/content/Intent".as_ptr());
        let init = jni!(
            env,
            GetMethodID,
            class,
            c"<init>".as_ptr(),
            c"(Ljava/lang/String;Landroid/net/Uri;)V".as_ptr()
        );
        let action = jni!(env, NewStringUTF, action.as_ptr());
        jni!(env, NewObject, class, init, action, uri)
    }
}

unsafe fn method(env: *mut JNIEnv, obj: jobject, name: &CStr, sig: &CStr) -> jni_sys::jmethodID {
    unsafe {
        let class = jni!(env, GetObjectClass, obj);
        jni!(env, GetMethodID, class, name.as_ptr(), sig.as_ptr())
    }
}

/// None if the last call threw or returned null.
unsafe fn checked(env: *mut JNIEnv, obj: jobject) -> Option<jobject> {
    unsafe {
        if jni!(env, ExceptionCheck) != 0 {
            jni!(env, ExceptionDescribe);
            jni!(env, ExceptionClear);
            return None;
        }
    }
    (!obj.is_null()).then_some(obj)
}

unsafe fn jstring(env: *mut JNIEnv, s: &str) -> jobject {
    let s = std::ffi::CString::new(s).unwrap_or_default();
    unsafe { jni!(env, NewStringUTF, s.as_ptr()) }
}

/// A CharSequence's toString(), or None for null.
unsafe fn char_sequence(env: *mut JNIEnv, s: jobject) -> Option<String> {
    if s.is_null() {
        return None;
    }
    unsafe {
        let to_string = method(env, s, c"toString", c"()Ljava/lang/String;");
        Some(string(env, jni!(env, CallObjectMethod, s, to_string)))
    }
}

unsafe fn string(env: *mut JNIEnv, s: jobject) -> String {
    if s.is_null() {
        return String::new();
    }
    unsafe {
        let chars = jni!(env, GetStringUTFChars, s, null_mut());
        let out = CStr::from_ptr(chars).to_string_lossy().into_owned();
        jni!(env, ReleaseStringUTFChars, s, chars);
        out
    }
}

fn log(message: &str) {
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(
            prio: c_int,
            tag: *const std::ffi::c_char,
            text: *const std::ffi::c_char,
        ) -> c_int;
    }
    let text = std::ffi::CString::new(message).unwrap_or_default();
    unsafe { __android_log_write(6, c"dumbtv".as_ptr(), text.as_ptr()) };
}
