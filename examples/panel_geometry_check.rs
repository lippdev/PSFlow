use gpui::{prelude::*, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::Cell, ffi::c_void, rc::Rc};
#[allow(dead_code)]
#[path = "../src/quality.rs"]
mod quality;

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowPos(
        hwnd: isize,
        top: isize,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    fn GetClientRect(hwnd: isize, rect: *mut [i32; 4]) -> i32;
    fn GetWindowRect(hwnd: isize, rect: *mut [i32; 4]) -> i32;
    fn GetDpiForWindow(hwnd: isize) -> u32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn IsChild(parent: isize, child: isize) -> i32;
    fn GetForegroundWindow() -> isize;
    fn GetWindow(hwnd: isize, command: u32) -> isize;
    fn SendMessageW(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize;
    fn GetCurrentThreadId() -> u32;
    fn EnumThreadWindows(
        thread: u32,
        callback: unsafe extern "system" fn(isize, usize) -> i32,
        data: usize,
    ) -> i32;
}
unsafe extern "C" {
    fn portal_attach_panel(media: *mut c_void, panel: isize);
    fn portal_panel(media: *mut c_void, show: bool, width: i32, height: i32);
    fn portal_floating_panel(media: *mut c_void, edge: i32, width: i32, height: i32);
    fn portal_stretch(media: *mut c_void, enabled: bool);
    fn portal_new(parent: isize, log: *const u16) -> *mut c_void;
    fn portal_free(media: *mut c_void);
    fn portal_tick(media: *mut c_void, sidebar: i32, show: bool) -> i32;
    fn portal_tick_rect(
        media: *mut c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        show: bool,
    ) -> i32;
    fn portal_quality(media: *mut c_void, values: *const f32, count: usize) -> bool;
}
fn hwnd(window: &Window) -> isize {
    let RawWindowHandle::Win32(h) = HasWindowHandle::window_handle(window).unwrap().as_raw() else {
        panic!("Win32 HWND required")
    };
    h.hwnd.get()
}
#[derive(Default)]
struct Hidden(Rc<Cell<Option<Size<Pixels>>>>);
impl Render for Hidden {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let size = Rc::clone(&self.0);
        canvas(
            move |bounds, _, _| size.set(Some(bounds.size)),
            |_, _, _, _| {},
        )
        .size_full()
    }
}

fn hidden(window: isize) {
    unsafe {
        assert_eq!(IsWindowVisible(window), 0);
        assert_ne!(GetForegroundWindow(), window);
    }
}

fn owned_video(parent: isize, panel: isize) -> isize {
    unsafe extern "system" fn visit(hwnd: isize, data: usize) -> i32 {
        let state = unsafe { &mut *(data as *mut (isize, isize, isize)) };
        if hwnd != state.1 && unsafe { GetWindow(hwnd, 4) } == state.0 {
            state.2 = hwnd;
            return 0;
        }
        1
    }
    let mut state = (parent, panel, 0);
    unsafe { EnumThreadWindows(GetCurrentThreadId(), visit, (&mut state as *mut _) as usize) };
    assert_ne!(state.2, 0, "missing owned video window");
    state.2
}

fn main() {
    Application::new().run(|cx| {
        let options = || WindowOptions {
            show: false,
            focus: false,
            is_resizable: false,
            is_minimizable: false,
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(860.), px(540.)),
            ))),
            titlebar: None,
            ..Default::default()
        };
        let owner = cx
            .open_window(options(), |_, cx| cx.new(|_| Hidden::default()))
            .unwrap();
        let layout = Rc::new(Cell::new(None));
        let panel = cx
            .open_window(options(), |_, cx| cx.new(|_| Hidden(Rc::clone(&layout))))
            .unwrap();
        let parent = owner.update(cx, |_, w, _| hwnd(w)).unwrap();
        let popup = panel.update(cx, |_, w, _| hwnd(w)).unwrap();
        let media = unsafe { portal_new(parent, std::ptr::null()) };
        assert!(!media.is_null());
        unsafe { portal_attach_panel(media, popup) };

        let fields = quality::schema();
        let mut values: Vec<_> = fields.iter().map(|field| field.initial).collect();
        for (key, value) in [("frameGenerationBackend", 10.), ("multiplier", 2.)] {
            values[fields.iter().position(|field| field.path == key).unwrap()] = value;
        }
        let values = quality::native_values(&values);
        assert!(unsafe { portal_quality(media, values.as_ptr(), values.len()) });
        unsafe { portal_tick(media, 0, false) };
        let video = owned_video(parent, popup);
        for _ in 0..2 {
            unsafe { portal_tick_rect(media, 12, 16, 320, 180, false) };
            assert_ne!(unsafe { IsChild(parent, video) }, 0, "PiP must embed the video");
            unsafe { portal_tick(media, 0, false) };
            assert_eq!(unsafe { IsChild(parent, video) }, 0);
            assert_eq!(owned_video(parent, popup), video);
        }
        let mut before = [0; 4];
        let mut after = [0; 4];
        assert_ne!(unsafe { GetWindowRect(video, &mut before) }, 0);
        unsafe { portal_tick(media, 320, false) };
        assert_eq!(owned_video(parent, popup), video);
        assert_ne!(unsafe { GetWindowRect(video, &mut after) }, 0);
        println!("WGC target stability: {before:?} → {after:?}");
        let stable = before == after;
        unsafe { portal_tick(media, 0, false) };
        assert_eq!(owned_video(parent, popup), video);
        assert_ne!(unsafe { GetWindowRect(video, &mut after) }, 0);
        assert_eq!(before, after);
        for edge in [1, 2] {
            unsafe {
                portal_stretch(media, edge == 1);
                portal_floating_panel(media, edge, 440, 48);
                portal_tick(media, 0, false);
            }
            assert_eq!(owned_video(parent, popup), video);
            assert_ne!(unsafe { GetWindowRect(video, &mut after) }, 0);
            assert_eq!(before, after, "Floating controls must not resize the capture target");
            assert_ne!(unsafe { SendMessageW(popup, 0x0084, 0, 0) }, -1);
        }
        unsafe {
            portal_panel(media, false, 100, 48);
            assert_eq!(SendMessageW(popup, 0x0084, 0, 0), -1);
            portal_panel(media, false, 320, 0);
            assert_ne!(SendMessageW(popup, 0x0084, 0, 0), -1);
        }
        unsafe { portal_free(media) };
        hidden(parent);
        hidden(popup);

        cx.spawn(async move |cx| {
            let mut valid = stable;
            for (phase, logical_width, logical_height) in [
                ("before first reveal: toast", 100, 48),
                ("first reveal: no activation", 320, 540),
                ("layout after another draw with no input", 320, 540),
                ("narrow window", 220, 320),
                ("toast between reveals", 100, 48),
                ("second reveal: no activation", 320, 540),
                ("fullscreen-sized", 320, 1080),
            ] {
                let dpi = unsafe { GetDpiForWindow(popup) };
                let width = (logical_width * dpi as i32 + 48) / 96;
                let height = (logical_height * dpi as i32 + 48) / 96;
                assert_ne!(
                    unsafe { SetWindowPos(popup, 0, 0, 0, width, height, 0x0014) },
                    0
                );
                let passed = cx
                    .update_window(panel.into(), |_, w, app| {
                        let mut rect = [0; 4];
                        assert_ne!(unsafe { GetClientRect(popup, &mut rect) }, 0);
                        hidden(popup);
                        let viewport = w.viewport_size();
                        w.draw(app).clear();
                        let painted = layout.get().unwrap();
                        println!(
                            "{phase}: requested={width}x{height} actual={rect:?} GPUI={viewport:?} layout={painted:?} dpi={dpi}"
                        );
                        rect == [0, 0, width, height]
                            && painted == viewport
                            && (f32::from(viewport.width) - logical_width as f32).abs() <= 1.
                            && (f32::from(viewport.height) - logical_height as f32).abs() <= 1.
                    })
                    .unwrap();
                valid &= passed;
            }
            if !valid {
                std::process::exit(1);
            }
            cx.update(|app| app.quit()).unwrap();
        })
        .detach();
    });
}
