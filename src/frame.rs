use super::*;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    UI::WindowsAndMessaging::*,
};
type Callback = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: HWND, cb: Callback, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(hwnd: HWND, cb: Callback, id: usize) -> i32;
    fn DefSubclassProc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetDpiForWindow(hwnd: HWND) -> u32;
    fn GetDoubleClickTime() -> u32;
}

// Coordinates in this function are logical client pixels, matching fox.slint.
fn zone(x: f32, y: f32, width: f32, height: f32, zoomed: bool) -> u32 {
    if !zoomed {
        match (x < 7., x >= width - 7., y < 7., y >= height - 7.) {
            (true, _, true, _) => return HTTOPLEFT,
            (_, true, true, _) => return HTTOPRIGHT,
            (true, _, _, true) => return HTBOTTOMLEFT,
            (_, true, _, true) => return HTBOTTOMRIGHT,
            (true, _, _, _) => return HTLEFT,
            (_, true, _, _) => return HTRIGHT,
            (_, _, true, _) => return HTTOP,
            (_, _, _, true) => return HTBOTTOM,
            _ => (),
        }
    }
    let controls = if width < 1000. { 630. } else { 770. };
    if y < 56. && !(x >= width - controls - 12. && x < width - 12. && (13. ..45.).contains(&y)) {
        HTCAPTION
    } else {
        HTCLIENT
    }
}

thread_local! {
    // Winit's window class omits CS_DBLCLKS. Track caption clicks only,
    // without changing double-click delivery to any other widget.
    static CLICK: std::cell::Cell<Option<(i32,i32,i32)>>=const{std::cell::Cell::new(None)};
}

unsafe extern "system" fn hit(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        let x = l.0 as i16 as i32;
        let y = (l.0 >> 16) as i16 as i32;
        if msg == WM_NCHITTEST {
            let mut r = RECT::default();
            let mut p = POINT { x, y };
            if GetClientRect(hwnd, &mut r).is_ok() && ScreenToClient(hwnd, &mut p).as_bool() {
                let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
                let kind = zone(
                    p.x as f32 / scale,
                    p.y as f32 / scale,
                    r.right as f32 / scale,
                    r.bottom as f32 / scale,
                    IsZoomed(hwnd).as_bool(),
                );
                if kind != HTCLIENT {
                    return LRESULT(kind as isize);
                }
            }
        }
        if matches!(msg, WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK) && w.0 == HTCAPTION as usize {
            let now = GetMessageTime();
            let double = CLICK
                .replace(Some((now, x, y)))
                .is_some_and(|(then, a, b)| {
                    now.wrapping_sub(then) as u32 <= GetDoubleClickTime()
                        && (x - a).abs() * 2 <= GetSystemMetrics(SM_CXDOUBLECLK)
                        && (y - b).abs() * 2 <= GetSystemMetrics(SM_CYDOUBLECLK)
                });
            if msg == WM_NCLBUTTONDBLCLK || double {
                CLICK.set(None);
                let action = if IsZoomed(hwnd).as_bool() {
                    SC_RESTORE
                } else {
                    SC_MAXIMIZE
                };
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_SYSCOMMAND,
                    WPARAM(action as usize),
                    LPARAM(0),
                );
                return LRESULT(0);
            }
            // Pass the original screen point directly to the native drag loop.
            return DefWindowProcW(hwnd, msg, w, l);
        }
        if matches!(msg, WM_LBUTTONDOWN | WM_NCLBUTTONDOWN | WM_WINDOWPOSCHANGED) {
            CLICK.set(None);
        }
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, hit, id);
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}
pub fn attach(window: &slint::Window) -> Result<()> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window.window_handle();
    let RawWindowHandle::Win32(raw) = handle
        .window_handle()
        .map_err(|e| anyhow::anyhow!("Window handle unavailable: {e}"))?
        .as_raw()
    else {
        anyhow::bail!("Expected a Windows window")
    };
    let h = HWND(raw.hwnd.get() as *mut _);
    ensure!(
        unsafe { SetWindowSubclass(h, hit, 1, 0) } != 0,
        "Could not attach the window controls."
    );
    Ok(())
}

#[test]
fn title_hit_test_protects_tabs_and_resize_handles() {
    for width in [850., 940., 1440., 2560.] {
        for zoom in [false, true] {
            assert_eq!(zone(60., 24., width, 800., zoom), HTCAPTION);
            assert_eq!(zone(width - 45., 24., width, 800., zoom), HTCLIENT);
            assert_eq!(zone(width - 615., 24., width, 800., zoom), HTCLIENT);
            assert_eq!(zone(width / 2., 57., width, 800., zoom), HTCLIENT);
            assert_eq!(
                zone(1., 1., width, 800., zoom),
                if zoom { HTCAPTION } else { HTTOPLEFT }
            );
        }
    }
}
pub struct Artwork {
    queue: mpsc::Sender<u32>,
    size: u32,
}
impl Artwork {
    pub fn new(ui: &Fox) -> Self {
        let weak = ui.as_weak();
        let (tx, rx) = mpsc::channel::<u32>();
        thread::spawn(move || {
            let Ok(exe) = std::env::current_exe() else {
                return;
            };
            let Ok(cover) = image::open(exe.with_file_name("cover.png")) else {
                return;
            };
            let original = cover.to_rgb8();
            while let Ok(mut width) = rx.recv() {
                while let Ok(n) = rx.try_recv() {
                    width = n;
                }
                let img = Self::scale(&original, width);
                if weak
                    .upgrade_in_event_loop(move |u| u.set_cover(slint::Image::from_rgb8(img)))
                    .is_err()
                {
                    break;
                }
            }
        });
        let mut a = Self { queue: tx, size: 0 };
        a.refresh(ui);
        a
    }
    pub fn scale(src: &image::RgbImage, width: u32) -> slint::SharedPixelBuffer<slint::Rgb8Pixel> {
        let height =
            ((width as f64 * src.height() as f64 / src.width() as f64).round() as u32).max(1);
        let out =
            image::imageops::resize(src, width, height, image::imageops::FilterType::CatmullRom);
        slint::SharedPixelBuffer::clone_from_slice(out.as_raw(), width, height)
    }
    fn width(ui: &Fox) -> u32 {
        (ui.get_art_width() * ui.window().scale_factor())
            .round()
            .clamp(1., 3840.) as u32
    }
    pub fn refresh(&mut self, ui: &Fox) {
        let width = Self::width(ui);
        if ui.get_page() == 0 && width != self.size {
            self.size = width;
            let _ = self.queue.send(width);
        }
    }
}
