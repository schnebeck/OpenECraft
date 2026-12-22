//! The print dialog of the system on the desktop (roadmap 1.9): Windows through
//! `PrintDlgExW` and GDI (the chosen pages drawn as pictures at up to [`MAX_DPI`]),
//! Linux through the print portal (`org.freedesktop.portal.Print`, which prints a
//! PDF), macOS through PDFKit. Where the system has none the caller prints through
//! the browser.

use super::PrintJob;
use resvg::{tiny_skia, usvg};

/// How a print went.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The pages went to the system (the spooling may still run).
    Started,
    /// The user closed the dialog without printing.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Cancelled,
    /// The system has no print dialog for the app (why).
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    Unavailable(String),
}

/// A message of a print that failed after the dialog, from the thread that spools.
pub type Report = Box<dyn Fn(String) + Send>;

/// The highest resolution the pages are drawn at for the printer: fine enough for
/// lines and texts of a drawing, and an A3 page stays about 70 MB.
pub const MAX_DPI: f32 = 300.0;

#[cfg(target_os = "windows")]
pub fn native(job: &PrintJob, report: Report) -> Result<Outcome, String> {
    windows::print(job, report)
}

#[cfg(target_os = "linux")]
pub fn native(job: &PrintJob, report: Report) -> Result<Outcome, String> {
    let conn = match zbus::blocking::Connection::session() {
        Ok(conn) => conn,
        Err(e) => return Ok(Outcome::Unavailable(e.to_string())),
    };
    if let Err(e) = linux::available(&conn) {
        return Ok(Outcome::Unavailable(e));
    }
    let pdf = (job.pdf)()?;
    let title = job.title.clone();
    std::thread::Builder::new()
        .name("print".into())
        .spawn(move || {
            if let Err(e) = linux::print(&conn, &title, pdf) {
                report(openecraft_i18n::tr_fmt!("Printing failed: {}", e));
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(Outcome::Started)
}

#[cfg(target_os = "macos")]
pub fn native(job: &PrintJob, _report: Report) -> Result<Outcome, String> {
    mac::print(job)
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn native(_job: &PrintJob, _report: Report) -> Result<Outcome, String> {
    Ok(Outcome::Unavailable("no print dialog on this system".into()))
}

/// Where a page goes on the printable area of the paper, in device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// The page is turned a quarter to the left (its top at the left edge of the paper).
    pub turned: bool,
}

/// A page of `mm` (width, height) on a printable `area` (device pixels, square
/// pixels assumed): as large as it fits, turned a quarter where that makes it larger
/// (a landscape page on portrait paper), in the middle.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
pub fn place(mm: (f32, f32), area: (i32, i32)) -> Placed {
    let (aw, ah) = (area.0.max(1) as f32, area.1.max(1) as f32);
    let (w, h) = (mm.0.max(0.001), mm.1.max(0.001));
    let straight = (aw / w).min(ah / h);
    let turned = (aw / h).min(ah / w);
    let turn = turned > straight * 1.001;
    let (scale, pw, ph) = if turn { (turned, h, w) } else { (straight, w, h) };
    let (width, height) = ((pw * scale).floor().max(1.0) as i32, (ph * scale).floor().max(1.0) as i32);
    Placed { x: (area.0 - width) / 2, y: (area.1 - height) / 2, width, height, turned: turn }
}

/// The size in pixels a page of `mm` is drawn at for a place of `placed`: the size of
/// the place, at most [`MAX_DPI`]; in the orientation of the page.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
pub fn raster_size(mm: (f32, f32), placed: &Placed) -> (u32, u32) {
    let (w, h) = if placed.turned { (placed.height, placed.width) } else { (placed.width, placed.height) };
    let most = mm.0 / 25.4 * MAX_DPI;
    let scale = if w as f32 > most { most / w as f32 } else { 1.0 };
    (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1))
}

/// The page `svg` drawn `size` pixels large on white.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
pub fn raster(svg: &str, size: (u32, u32), fonts: std::sync::Arc<usvg::fontdb::Database>) -> Result<tiny_skia::Pixmap, String> {
    let family = fonts.family_name(&usvg::fontdb::Family::SansSerif).to_string();
    let options = usvg::Options { fontdb: fonts, font_family: family, ..Default::default() };
    let tree = usvg::Tree::from_str(svg, &options).map_err(|e| e.to_string())?;
    let mut pixmap = tiny_skia::Pixmap::new(size.0, size.1).ok_or("page too large")?;
    pixmap.fill(tiny_skia::Color::WHITE);
    let (sw, sh) = (tree.size().width().max(0.001), tree.size().height().max(0.001));
    resvg::render(&tree, tiny_skia::Transform::from_scale(size.0 as f32 / sw, size.1 as f32 / sh), &mut pixmap.as_mut());
    Ok(pixmap)
}

/// The pixels of `pixmap` as a top-down device independent bitmap (blue, green, red,
/// unused), turned a quarter to the left when `turned`: its width, height and bytes.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
pub fn bitmap(pixmap: &tiny_skia::Pixmap, turned: bool) -> (u32, u32, Vec<u8>) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let src = pixmap.data();
    let (bw, bh) = if turned { (h, w) } else { (w, h) };
    let mut out = vec![0u8; (bw * bh * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let s = ((y * w + x) * 4) as usize;
            // Turned left: the top row of the page becomes the left column, read upwards.
            let (dx, dy) = if turned { (y, w - 1 - x) } else { (x, y) };
            let d = ((dy * bw + dx) * 4) as usize;
            // Drawn on white: every pixel is opaque, premultiplied equals straight.
            out[d] = src[s + 2];
            out[d + 1] = src[s + 1];
            out[d + 2] = src[s];
        }
    }
    (bw, bh, out)
}

/// Fonts for the texts of the pages: Arial of the system where there is one (the
/// font the pages name), then egui's own and the bundled Chinese, Japanese and Korean.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
pub fn fonts() -> std::sync::Arc<usvg::fontdb::Database> {
    use std::sync::{Arc, OnceLock};
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            #[cfg(target_os = "windows")]
            {
                let dir = std::path::Path::new(&std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");
                for name in ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf", "cour.ttf", "courbd.ttf"] {
                    if let Ok(data) = std::fs::read(dir.join(name)) {
                        db.load_font_data(data);
                    }
                }
            }
            for data in egui::FontDefinitions::default().font_data.values() {
                db.load_font_data((*data.font).as_ref().to_vec());
            }
            for font in &openecraft_fonts::CJK {
                db.load_font_data(font.data.to_vec());
            }
            let has = |family: &str| db.faces().any(|f| f.families.iter().any(|(n, _)| n == family));
            let family = if has("Arial") {
                Some("Arial".to_string())
            } else {
                db.faces().flat_map(|f| f.families.iter()).map(|(name, _)| name.clone()).find(|n| n.starts_with("Ubuntu"))
            };
            if let Some(family) = family {
                db.set_sans_serif_family(family.clone());
                db.set_serif_family(family);
            }
            Arc::new(db)
        })
        .clone()
}

#[cfg(target_os = "windows")]
mod windows {
    use super::{Outcome, PrintJob, Report};
    use windows_sys::Win32::Foundation::{GlobalFree, HWND};
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteDC, GetDeviceCaps, SetStretchBltMode, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE, HDC, HORZRES, SRCCOPY, VERTRES,
    };
    use windows_sys::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        PrintDlgExW, PD_CURRENTPAGE, PD_NOSELECTION, PD_PAGENUMS, PD_RESULT_PRINT, PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGEXW, PRINTPAGERANGE,
        START_PAGE_GENERAL,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    /// The device context of the printer, used by the thread that spools.
    struct Printer(HDC);
    // SAFETY: the context is handed to one thread and used and deleted only there.
    unsafe impl Send for Printer {}

    /// Ranges the dialog can return.
    const MAX_RANGES: usize = 32;

    pub fn print(job: &PrintJob, report: Report) -> Result<Outcome, String> {
        let count = job.pages.len();
        if count == 0 {
            return Ok(Outcome::Cancelled);
        }
        let mut ranges = [PRINTPAGERANGE { nFromPage: 0, nToPage: 0 }; MAX_RANGES];
        // SAFETY: plain calls of user32; the dialog needs an owner window.
        let owner: HWND = unsafe {
            let active = GetActiveWindow();
            if active.is_null() {
                GetForegroundWindow()
            } else {
                active
            }
        };
        // SAFETY: an all-zero PRINTDLGEXW is valid (no handles, no pointers).
        let mut pd: PRINTDLGEXW = unsafe { std::mem::zeroed() };
        pd.lStructSize = std::mem::size_of::<PRINTDLGEXW>() as u32;
        pd.hwndOwner = owner;
        pd.Flags = PD_RETURNDC | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE;
        pd.nMaxPageRanges = MAX_RANGES as u32;
        pd.lpPageRanges = ranges.as_mut_ptr();
        pd.nMinPage = 1;
        pd.nMaxPage = count as u32;
        pd.nCopies = 1;
        pd.nStartPage = START_PAGE_GENERAL;
        // SAFETY: `pd` and `ranges` live for the call; the dialog is modal.
        let result = unsafe { PrintDlgExW(&mut pd) };
        // SAFETY: the dialog's memory handles are ours to free (null is allowed).
        unsafe {
            GlobalFree(pd.hDevMode);
            GlobalFree(pd.hDevNames);
        }
        if result < 0 {
            return Err(format!("PrintDlgEx 0x{:08x}", result as u32));
        }
        let hdc = pd.hDC;
        if pd.dwResultAction != PD_RESULT_PRINT || hdc.is_null() {
            if !hdc.is_null() {
                // SAFETY: the context of the dialog, not used elsewhere.
                unsafe { DeleteDC(hdc) };
            }
            return Ok(Outcome::Cancelled);
        }
        let ranges: Vec<(u32, u32)> = if pd.Flags & PD_PAGENUMS != 0 {
            ranges[..(pd.nPageRanges as usize).min(MAX_RANGES)].iter().map(|r| (r.nFromPage, r.nToPage)).collect()
        } else {
            Vec::new()
        };
        let current = pd.Flags & PD_CURRENTPAGE != 0;
        let chosen = super::chosen(count, &ranges, current.then_some(job.current));
        let printer = Printer(hdc);
        let pages: Result<Vec<_>, String> = chosen.iter().map(|&k| (job.svg)(job.pages[k])).collect();
        let pages = match pages {
            Ok(pages) => pages,
            Err(e) => {
                // SAFETY: as above.
                unsafe { DeleteDC(printer.0) };
                return Err(e);
            }
        };
        let title = job.title.clone();
        std::thread::Builder::new()
            .name("print".into())
            .spawn(move || {
                let printer = printer;
                let result = spool(printer.0, &title, &pages);
                // SAFETY: the context is not used after this.
                unsafe { DeleteDC(printer.0) };
                if let Err(e) = result {
                    report(openecraft_i18n::tr_fmt!("Printing failed: {}", e));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Outcome::Started)
    }

    /// Prints `pages` (SVG and size in mm) as one document on the printer.
    fn spool(hdc: HDC, title: &str, pages: &[(String, (f32, f32))]) -> Result<(), String> {
        let name: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let doc = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: name.as_ptr(), lpszOutput: std::ptr::null(), lpszDatatype: std::ptr::null(), fwType: 0 };
        // SAFETY: `doc` and `name` live for the call.
        if unsafe { StartDocW(hdc, &doc) } <= 0 {
            return Err("StartDoc".into());
        }
        let fonts = super::fonts();
        for (svg, mm) in pages {
            if let Err(e) = page(hdc, svg, *mm, fonts.clone()) {
                // SAFETY: the document started above.
                unsafe { AbortDoc(hdc) };
                return Err(e);
            }
        }
        // SAFETY: the document started above.
        if unsafe { EndDoc(hdc) } <= 0 {
            return Err("EndDoc".into());
        }
        Ok(())
    }

    fn page(hdc: HDC, svg: &str, mm: (f32, f32), fonts: std::sync::Arc<resvg::usvg::fontdb::Database>) -> Result<(), String> {
        // SAFETY: queries of a valid printer context.
        let area = unsafe { (GetDeviceCaps(hdc, HORZRES as i32), GetDeviceCaps(hdc, VERTRES as i32)) };
        let placed = super::place(mm, area);
        let pixmap = super::raster(svg, super::raster_size(mm, &placed), fonts)?;
        let (w, h, bits) = super::bitmap(&pixmap, placed.turned);
        drop(pixmap);
        // SAFETY: an all-zero header is valid; the fields are set below.
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            // Negative: the rows go from the top down.
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..info.bmiHeader
        };
        // SAFETY: `bits` holds `w * h` pixels of 32 bits as `info` says.
        unsafe {
            if StartPage(hdc) <= 0 {
                return Err("StartPage".into());
            }
            SetStretchBltMode(hdc, HALFTONE);
            let lines = StretchDIBits(hdc, placed.x, placed.y, placed.width, placed.height, 0, 0, w as i32, h as i32, bits.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY);
            if lines == 0 {
                EndPage(hdc);
                return Err("StretchDIBits".into());
            }
            if EndPage(hdc) <= 0 {
                return Err("EndPage".into());
            }
        }
        Ok(())
    }
}

/// The positions (in the pages of the job) of the pages to print: those of the
/// `ranges` (pages counted from 1, both ends included), the `current` one, or all.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
pub fn chosen(count: usize, ranges: &[(u32, u32)], current: Option<usize>) -> Vec<usize> {
    if let Some(current) = current {
        return if current < count { vec![current] } else { Vec::new() };
    }
    if ranges.is_empty() {
        return (0..count).collect();
    }
    let mut out = Vec::new();
    for &(from, to) in ranges {
        let (from, to) = (from.min(to), from.max(to));
        for n in from.max(1)..=to.min(count as u32) {
            out.push(n as usize - 1);
        }
    }
    out
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::HashMap;
    use std::os::fd::AsFd;
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{Fd, OwnedValue, Value};

    const DESKTOP: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const PRINT: &str = "org.freedesktop.portal.Print";

    fn portal(conn: &Connection) -> Result<Proxy<'static>, String> {
        Proxy::new(conn, DESKTOP, PATH, PRINT).map_err(|e| e.to_string())
    }

    /// Whether the desktop has the print portal.
    pub fn available(conn: &Connection) -> Result<(), String> {
        portal(conn)?.get_property::<u32>("version").map(|_| ()).map_err(|e| e.to_string())
    }

    /// Shows the print dialog of the desktop and prints the `pdf` as it says.
    pub fn print(conn: &Connection, title: &str, pdf: Vec<u8>) -> Result<(), String> {
        let portal = portal(conn)?;
        let none = HashMap::<&str, Value>::new();
        let handle = new_handle();
        let (code, results) = request(conn, &portal, "PreparePrint", &handle, &("", title, none.clone(), none, options(&handle, None)))?;
        if code != 0 {
            // 1: cancelled by the user; 2: the dialog ended otherwise.
            return if code == 1 { Ok(()) } else { Err(format!("PreparePrint {code}")) };
        }
        let token = results.get("token").and_then(|v| u32::try_from(v).ok()).ok_or("no token")?;
        let path = std::env::temp_dir().join(format!("openecraft_print_{}.pdf", super::super::random_token()));
        std::fs::write(&path, pdf).map_err(|e| e.to_string())?;
        let file = std::fs::File::open(&path).map_err(|e| e.to_string());
        let _ = std::fs::remove_file(&path);
        let file = file?;
        let handle = new_handle();
        let (code, _) = request(conn, &portal, "Print", &handle, &("", title, Fd::from(file.as_fd()), options(&handle, Some(token))))?;
        if code > 1 {
            return Err(format!("Print {code}"));
        }
        Ok(())
    }

    fn options(handle: &str, token: Option<u32>) -> HashMap<&str, Value<'_>> {
        let mut options = HashMap::from([("handle_token", Value::from(handle)), ("modal", Value::from(true))]);
        if let Some(token) = token {
            options.insert("token", Value::from(token));
        }
        options
    }

    /// A token for the path of a request.
    fn new_handle() -> String {
        format!("openecraft{}", &super::super::random_token()[..16])
    }

    /// Calls `method` with `body` (whose options name `handle`) and waits for the
    /// answer of its request: the response code and the results.
    fn request<B>(conn: &Connection, portal: &Proxy<'_>, method: &str, handle: &str, body: &B) -> Result<(u32, HashMap<String, OwnedValue>), String>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        let sender = conn.unique_name().ok_or("no name on the bus")?.trim_start_matches(':').replace('.', "_");
        let path = format!("{PATH}/request/{sender}/{handle}");
        let request = Proxy::new(conn, DESKTOP, path, "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
        // Subscribed before the call, so that the answer cannot come first.
        let mut responses = request.receive_signal("Response").map_err(|e| e.to_string())?;
        portal.call_method(method, body).map_err(|e| e.to_string())?;
        let msg = responses.next().ok_or("no answer of the print portal")?;
        msg.body().deserialize::<(u32, HashMap<String, OwnedValue>)>().map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{Outcome, PrintJob};
    use objc2::AllocAnyThread;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSPrintInfo;
    use objc2_foundation::NSData;
    use objc2_pdf_kit::{PDFDocument, PDFPrintScalingMode};

    /// The print panel of macOS for the PDF of the pages, modal on the main thread.
    pub fn print(job: &PrintJob) -> Result<Outcome, String> {
        let Some(mtm) = MainThreadMarker::new() else {
            return Ok(Outcome::Unavailable("not on the main thread".into()));
        };
        let pdf = (job.pdf)()?;
        let data = NSData::with_bytes(&pdf);
        // SAFETY: PDFKit reads the data; an unreadable PDF gives none.
        let doc = unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &data) }.ok_or("PDFKit cannot read the PDF")?;
        let info = NSPrintInfo::sharedPrintInfo();
        // SAFETY: called on the main thread with a valid document and print info.
        let op = unsafe { doc.printOperationForPrintInfo_scalingMode_autoRotate(Some(&info), PDFPrintScalingMode::PageScaleToFit, true, mtm) }.ok_or("PDFKit has no print operation")?;
        Ok(if op.runOperation() { Outcome::Started } else { Outcome::Cancelled })
    }
}

#[cfg(test)]
mod tests;
