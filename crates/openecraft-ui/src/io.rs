//! Platform specific file handling: native file dialogs on desktop, file picker and
//! downloads in the browser. Generic over the application's kinds of files.

use openecraft_base::fsys::mirror::{self, MirrorFs};
use openecraft_base::fsys::FileSystem as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Runs work off the desktop UI thread, including on single-core machines.
/// The browser has no worker threads and runs it immediately.
pub fn background(work: impl FnOnce() + Send + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(work);
    #[cfg(target_arch = "wasm32")]
    work();
}

/// Whether [`background`] runs its work beside the window: the browser has no worker
/// threads, long work is done there a step with each frame.
pub fn threads() -> bool {
    cfg!(not(target_arch = "wasm32"))
}

/// Sends a request and waits for the answer (renewing a sign-in in the background).
/// The browser cannot wait: there it fails.
pub fn fetch_blocking(request: &openecraft_client::ehttp::Request) -> openecraft_client::ehttp::Result<openecraft_client::ehttp::Response> {
    #[cfg(not(target_arch = "wasm32"))]
    return openecraft_client::ehttp::fetch_blocking(request);
    #[cfg(target_arch = "wasm32")]
    {
        let _ = request;
        Err("blocking requests are not available in the browser".into())
    }
}

/// Lets the requests of a web page send the cookies of its own site, as `fetch` of the
/// browser does (`ehttp` sends none): the sign-in of Cloudflare Access in front of the
/// servers beside the page. Called once at the start; nothing to do on the desktop.
pub fn send_site_cookies() {
    #[cfg(target_arch = "wasm32")]
    openecraft_client::set_prepare(|request| request.credentials = openecraft_client::ehttp::Credentials::SameOrigin);
}

/// What a file is opened for; provides the file dialog filter.
pub trait FileKind: Copy + Send + 'static {
    /// Filter name and extensions.
    fn filter(self) -> (&'static str, &'static [&'static str]);

    /// A file of this kind can be saved back where it was opened: a browser that
    /// allows it ([`can_write_back`]) hands over a [`Handle`] with it.
    fn writable(self) -> bool {
        false
    }

    /// The folder the dialog opening a file of this kind starts in (a default folder of
    /// the user); none: where the system's dialog starts.
    fn start_folder(self) -> Option<String> {
        None
    }
}

/// `folder` if it is a folder there is: a dialog starts in it.
pub fn existing_folder(folder: Option<&str>) -> Option<&str> {
    folder.map(str::trim).filter(|f| !f.is_empty() && std::path::Path::new(f).is_dir())
}

/// A file dialog of the system that starts in `folder` when it is there.
#[cfg(not(target_arch = "wasm32"))]
fn dialog(folder: Option<&str>) -> rfd::FileDialog {
    match existing_folder(folder) {
        Some(f) => rfd::FileDialog::new().set_directory(f),
        None => rfd::FileDialog::new(),
    }
}

/// A file or folder opened in the browser that the program may write back to
/// (the File System Access of Chromium browsers): [`Loaded::handle`],
/// [`FileIo::write_back`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Handle(usize);

/// What [`FileIo::write_back`] writes.
pub enum Write {
    /// The whole file.
    File(Vec<u8>),
    /// Files of a folder to write, in this order, and to remove after them (paths
    /// below it, separated by `/`). Nothing is written when a file of `guards` is
    /// no longer as it was.
    Folder { writes: Vec<(String, Vec<u8>)>, removes: Vec<String>, guards: Vec<Guard> },
}

/// A file of a folder as it was when it was read (none: there was none). A write
/// back may find it so, or as the write leaves it ([`changed_files`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Guard {
    pub path: String,
    pub was: Option<Vec<u8>>,
}

/// Why a write back failed.
#[derive(Clone, Debug, PartialEq)]
pub enum WriteError {
    /// Files of [`Write::Folder::guards`] that another program changed: nothing was
    /// written.
    Changed(Vec<String>),
    Failed(String),
}

/// The files of the guards of `write` that `disk` (path and content now) holds
/// neither as they were nor as the write leaves them.
pub fn changed_files(write: &Write, disk: &[(String, Option<Vec<u8>>)]) -> Vec<String> {
    let Write::Folder { writes, removes, guards } = write else { return Vec::new() };
    let now = |path: &str| disk.iter().find(|(p, _)| p == path).and_then(|(_, content)| content.as_deref());
    guards
        .iter()
        .filter(|guard| {
            let is = now(&guard.path);
            let after = match writes.iter().find(|(path, _)| *path == guard.path) {
                Some((_, content)) => Some(content.as_slice()),
                None if removes.contains(&guard.path) => None,
                None => guard.was.as_deref(),
            };
            is != guard.was.as_deref() && is != after
        })
        .map(|guard| guard.path.clone())
        .collect()
}

/// Releases the files and folders the browser opened to write back to, except
/// `keep` (and the browser's permission with them).
pub fn keep_handles(keep: &[Handle]) {
    #[cfg(target_arch = "wasm32")]
    web_files::keep_only(keep);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = keep;
}

/// The browser lets the program write back to the files and folders it opens.
pub fn can_write_back() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web_files::can_pick();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

pub struct Loaded<K> {
    pub purpose: K,
    /// Native: full path. Web: file name.
    pub name: String,
    /// Raw file content (binary STL files are not text).
    pub bytes: Vec<u8>,
    /// The files of a folder picked in the browser ([`FileIo::open_folder`]): every
    /// path below it (separated by `/`) with the content of those it selected.
    pub folder: Option<Vec<(String, Vec<u8>)>>,
    /// The file or folder to write back to ([`FileKind::writable`]).
    pub handle: Option<Handle>,
}

impl<K> Loaded<K> {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

pub struct FileIo<K> {
    inbox: Arc<Mutex<Vec<Loaded<K>>>>,
    /// Writes back that finished ([`FileIo::write_back`]).
    written: Arc<Mutex<Vec<Written>>>,
    /// Why opening failed in the browser (not when the user cancelled), or a print
    /// after its dialog.
    failed: Arc<Mutex<Vec<String>>>,
}

/// A finished write back: the file or folder and whether it was written.
pub type Written = (Handle, Result<(), WriteError>);

impl<K> Default for FileIo<K> {
    fn default() -> Self {
        FileIo { inbox: Arc::default(), written: Arc::default(), failed: Arc::default() }
    }
}

impl<K> Clone for FileIo<K> {
    fn clone(&self) -> Self {
        FileIo { inbox: self.inbox.clone(), written: self.written.clone(), failed: self.failed.clone() }
    }
}

impl<K: FileKind> FileIo<K> {
    /// Reads a file dropped onto the window: on the desktop the file at `path` (the
    /// dropped one or one found in a dropped folder), in the browser the dropped file.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_dropped(&self, _ctx: &egui::Context, path: &str, _file: egui::DroppedFileHandle, purpose: K) -> Result<(), String> {
        self.open_path(path, purpose)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn open_dropped(&self, ctx: &egui::Context, path: &str, file: egui::DroppedFileHandle, purpose: K) -> Result<(), String> {
        let (inbox, failed, ctx, name) = (self.inbox.clone(), self.failed.clone(), ctx.clone(), path.to_string());
        wasm_bindgen_futures::spawn_local(async move {
            match file.bytes_async().await {
                Ok(bytes) => {
                    if let Ok(mut inbox) = inbox.lock() {
                        inbox.push(Loaded { purpose, name, bytes, folder: None, handle: None });
                    }
                }
                Err(e) => {
                    if let Ok(mut failed) = failed.lock() {
                        failed.push(openecraft_i18n::tr_fmt!("Cannot read {}: {}", name, e));
                    }
                }
            }
            ctx.request_repaint();
        });
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(&self, _ctx: &egui::Context, purpose: K) {
        let (name, ext) = purpose.filter();
        let Some(path) = dialog(purpose.start_folder().as_deref())
            .add_filter(name, ext)
            .pick_file()
        else {
            return;
        };
        if let Err(e) = self.open_path(&path.display().to_string(), purpose) {
            log::error!("Could not read {}: {e}", path.display());
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn open(&self, ctx: &egui::Context, purpose: K) {
        if purpose.writable() && web_files::can_pick() {
            return self.open_writable(ctx, purpose);
        }
        let inbox = self.inbox.clone();
        let ctx = ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let (name, ext) = purpose.filter();
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter(name, ext)
                .pick_file()
                .await
            else {
                return;
            };
            let bytes = file.read().await;
            if let Ok(mut inbox) = inbox.lock() {
                inbox.push(Loaded { purpose, name: file.file_name(), bytes, folder: None, handle: None });
            }
            ctx.request_repaint();
        });
    }

    /// [`FileIo::open`] with a handle to write the file back to.
    #[cfg(target_arch = "wasm32")]
    fn open_writable(&self, ctx: &egui::Context, purpose: K) {
        let (name, ext) = purpose.filter();
        let accept: Vec<String> = ext.iter().filter(|e| **e != "*").map(|e| format!(".{e}")).collect();
        let types = if accept.is_empty() { serde_json::json!([]) } else { serde_json::json!([{ "description": name, "accept": { "application/octet-stream": accept } }]) };
        let types = js_sys::JSON::parse(&types.to_string()).unwrap_or(wasm_bindgen::JsValue::UNDEFINED);
        let picked = match web_files::pick_file(&types) {
            Ok(picked) => picked,
            Err(e) => return self.fail(ctx, web_files::failure(e)),
        };
        let (io, ctx) = (self.clone(), ctx.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let handle = match wasm_bindgen_futures::JsFuture::from(picked).await {
                Ok(handle) => handle,
                Err(e) => return io.fail(&ctx, web_files::failure(e)),
            };
            let name = web_files::name(&handle);
            let bytes = match wasm_bindgen_futures::JsFuture::from(web_files::read_handle(&handle)).await {
                Ok(bytes) => bytes,
                Err(e) => return io.fail(&ctx, Some(openecraft_i18n::tr_fmt!("Cannot read {}: {}", name, web_files::text(e)))),
            };
            let inbox = io.inbox;
            if let Ok(mut inbox) = inbox.lock() {
                inbox.push(Loaded { purpose, name, bytes: js_sys::Uint8Array::new(&bytes).to_vec(), folder: None, handle: Some(web_files::keep(handle)) });
            }
            ctx.request_repaint();
        });
    }
}

impl<K: FileKind> FileIo<K> {
    /// Asks for a folder in the browser and reads the files `select` picks from the
    /// paths below it (the others are listed without content); the result comes as a
    /// [`Loaded`] named `name` with [`Loaded::folder`], and a [`Handle`] to write to
    /// where the browser allows it (the picker then starts at `start`). Desktop
    /// programs open the files of a folder by path, so there it does nothing (see
    /// [`can_open_folder`]).
    #[cfg(target_arch = "wasm32")]
    pub fn open_folder(&self, ctx: &egui::Context, purpose: K, name: &str, start: Option<Handle>, select: impl Fn(&[String]) -> Vec<usize> + 'static) {
        use wasm_bindgen::JsValue;
        use wasm_bindgen_futures::JsFuture;
        let (io, name) = (self.clone(), name.to_string());
        if web_files::can_pick() {
            // Read access only: writing is asked for at the first save.
            let start = start.and_then(web_files::get).unwrap_or(JsValue::UNDEFINED);
            let picked = match web_files::pick_folder(&start) {
                Ok(picked) => picked,
                Err(e) => return self.fail(ctx, web_files::failure(e)),
            };
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let root = match JsFuture::from(picked).await {
                    Ok(root) => root,
                    Err(e) => return io.fail(&ctx, web_files::failure(e)),
                };
                let listed = match JsFuture::from(web_files::list_folder(&root)).await {
                    Ok(listed) => listed,
                    Err(e) => return io.fail(&ctx, Some(openecraft_i18n::tr_fmt!("Cannot read {}: {}", web_files::name(&root), web_files::text(e)))),
                };
                let listed: Vec<(String, JsValue)> = js_sys::Array::from(&listed)
                    .iter()
                    .map(|entry| {
                        let entry = js_sys::Array::from(&entry);
                        (entry.get(0).as_string().unwrap_or_default(), entry.get(1))
                    })
                    .collect();
                let paths: Vec<String> = listed.iter().map(|(path, _)| path.clone()).collect();
                let wanted = select(&paths);
                let mut folder: Vec<(String, Vec<u8>)> = paths.into_iter().map(|path| (path, Vec::new())).collect();
                for at in wanted {
                    let (Some((_, file)), Some((path, content))) = (listed.get(at), folder.get_mut(at)) else { continue };
                    match JsFuture::from(web_files::read_handle(file)).await {
                        Ok(bytes) => *content = js_sys::Uint8Array::new(&bytes).to_vec(),
                        Err(e) => return io.fail(&ctx, Some(openecraft_i18n::tr_fmt!("Cannot read {}: {}", path, web_files::text(e)))),
                    }
                }
                let handle = web_files::keep(root);
                if let Ok(mut inbox) = io.inbox.lock() {
                    inbox.push(Loaded { purpose, name, bytes: Vec::new(), folder: Some(folder), handle: Some(handle) });
                }
                ctx.request_repaint();
            });
            return;
        }
        // The input element of the picker is removed when it answers, also when cancelled.
        let picked = web_files::pick_files();
        let ctx = ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let list = match JsFuture::from(picked).await {
                Ok(list) if !list.is_null() => js_sys::Array::from(&list),
                _ => return,
            };
            let files: Vec<web_sys::File> = list.iter().filter_map(|f| wasm_bindgen::JsCast::dyn_into(f).ok()).collect();
            let paths: Vec<String> = files
                .iter()
                .map(|f| js_sys::Reflect::get(f, &"webkitRelativePath".into()).ok().and_then(|v| v.as_string()).filter(|p| !p.is_empty()).unwrap_or_else(|| f.name()))
                .collect();
            let wanted = select(&paths);
            let mut folder: Vec<(String, Vec<u8>)> = paths.into_iter().map(|path| (path, Vec::new())).collect();
            for at in wanted {
                let (Some(file), Some((path, content))) = (files.get(at), folder.get_mut(at)) else { continue };
                match JsFuture::from(file.array_buffer()).await {
                    Ok(buffer) => *content = js_sys::Uint8Array::new(&buffer).to_vec(),
                    Err(e) => return io.fail(&ctx, Some(openecraft_i18n::tr_fmt!("Cannot read {}: {}", path, web_files::text(e)))),
                }
            }
            if let Ok(mut inbox) = io.inbox.lock() {
                inbox.push(Loaded { purpose, name, bytes: Vec::new(), folder: Some(folder), handle: None });
            }
            ctx.request_repaint();
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_folder(&self, _ctx: &egui::Context, _purpose: K, _name: &str, _start: Option<Handle>, _select: impl Fn(&[String]) -> Vec<usize> + 'static) {}
}

/// The browser can hand over the files of a folder ([`FileIo::open_folder`]).
pub fn can_open_folder() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let input = web_sys::window().and_then(|w| w.document()).and_then(|d| d.create_element("input").ok());
        input.is_some_and(|input| js_sys::Reflect::has(&input, &"webkitdirectory".into()).unwrap_or(false))
    }
    #[cfg(not(target_arch = "wasm32"))]
    false
}

impl<K> FileIo<K> {
    /// Takes a file that finished loading (the web picker is asynchronous).
    pub fn poll(&self) -> Option<Loaded<K>> {
        self.inbox.lock().ok()?.pop()
    }

    /// Takes the message of an open that failed in the browser or of a print.
    pub fn poll_failed(&self) -> Option<String> {
        self.failed.lock().ok()?.pop()
    }

    /// An open failed (none: the user cancelled it).
    #[cfg(target_arch = "wasm32")]
    fn fail(&self, ctx: &egui::Context, message: Option<String>) {
        if let (Some(message), Ok(mut failed)) = (message, self.failed.lock()) {
            failed.push(message);
            ctx.request_repaint();
        }
    }

    /// Writes back to a file or folder the browser opened; the result comes from
    /// [`FileIo::poll_written`].
    pub fn write_back(&self, ctx: &egui::Context, handle: Handle, write: Write) {
        #[cfg(target_arch = "wasm32")]
        {
            let (written, ctx) = (self.written.clone(), ctx.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let result = match web_files::get(handle) {
                    Some(target) => web_files::write(&target, write).await,
                    None => Err(WriteError::Failed("the file is no longer open".to_string())),
                };
                if let Ok(mut written) = written.lock() {
                    written.push((handle, result));
                }
                ctx.request_repaint();
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (ctx, write);
            if let Ok(mut written) = self.written.lock() {
                written.push((handle, Err(WriteError::Failed("no file handles on the desktop".to_string()))));
            }
        }
    }

    /// Takes a write back that finished ([`FileIo::write_back`]).
    pub fn poll_written(&self) -> Option<Written> {
        self.written.lock().ok()?.pop()
    }

    /// Reads a file by path, e.g. a project passed on the command line (desktop only); the
    /// error of a file that cannot be read.
    pub fn open_path(&self, path: &str, purpose: K) -> Result<(), String> {
        let bytes = read_file(path)?;
        if let Ok(mut inbox) = self.inbox.lock() {
            inbox.push(Loaded { purpose, name: path.to_string(), bytes, folder: None, handle: None });
        }
        Ok(())
    }

    /// Asks for a location and writes the file. Returns the chosen path / name.
    pub fn save_as(&self, suggested: &str, filter: (&str, &str), content: &str) -> Result<Option<String>, String> {
        self.save_bytes_as(suggested, filter, content.as_bytes())
    }

    /// [`FileIo::save_as`] whose dialog starts in `folder` (a default folder of the user).
    pub fn save_as_in(&self, folder: Option<&str>, suggested: &str, filter: (&str, &str), content: &str) -> Result<Option<String>, String> {
        self.save_bytes_as_in(folder, suggested, filter, content.as_bytes())
    }

    /// Like [`FileIo::save_as`] for binary content.
    pub fn save_bytes_as(&self, suggested: &str, filter: (&str, &str), content: &[u8]) -> Result<Option<String>, String> {
        self.save_bytes_as_in(None, suggested, filter, content)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_bytes_as_in(&self, folder: Option<&str>, suggested: &str, filter: (&str, &str), content: &[u8]) -> Result<Option<String>, String> {
        let Some(path) = dialog(folder).add_filter(filter.0, &[filter.1]).set_file_name(suggested).save_file()
        else {
            return Ok(None);
        };
        std::fs::write(&path, content).map_err(|e| e.to_string())?;
        Ok(Some(path.display().to_string()))
    }

    /// In the browser "save as" is a download.
    #[cfg(target_arch = "wasm32")]
    fn save_bytes_as_in(&self, _folder: Option<&str>, suggested: &str, filter: (&str, &str), content: &[u8]) -> Result<Option<String>, String> {
        download(suggested, mime_type(filter.1), content).map_err(|e| format!("{e:?}"))?;
        Ok(Some(suggested.to_string()))
    }

    /// Asks where to save without writing anything (desktop only): for content that
    /// is more than one file.
    pub fn pick_save(&self, suggested: &str, filter: (&str, &str)) -> Option<String> {
        self.pick_save_in(None, suggested, filter)
    }

    /// [`FileIo::pick_save`] whose dialog starts in `folder` (a default folder of the user).
    pub fn pick_save_in(&self, folder: Option<&str>, suggested: &str, filter: (&str, &str)) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            dialog(folder).add_filter(filter.0, &[filter.1]).set_file_name(suggested).save_file().map(|p| p.display().to_string())
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (folder, suggested, filter);
            None
        }
    }

    /// Writes to a known location (native) or downloads again (web).
    pub fn save_to(&self, path: &str, content: &str) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::fs::write(path, content).map_err(|e| e.to_string())
        }
        #[cfg(target_arch = "wasm32")]
        {
            download(path, "application/json", content.as_bytes()).map_err(|e| format!("{e:?}"))
        }
    }

    pub fn can_save_in_place() -> bool {
        cfg!(not(target_arch = "wasm32"))
    }

    /// The app runs in a window of its own (desktop), not in a browser tab.
    pub fn has_own_window() -> bool {
        cfg!(not(target_arch = "wasm32"))
    }
}

/// MIME type of a download by file extension.
pub fn mime_type(ext: &str) -> &'static str {
    match ext {
        "svg" => "image/svg+xml",
        "html" => "text/html",
        "csv" => "text/csv",
        "pdf" => "application/pdf",
        "dxf" => "application/dxf",
        "dwg" => "image/vnd.dwg",
        "igs" | "iges" => "model/iges",
        "x_t" => "model/vnd.parasolid.transmit.text",
        "x_b" => "model/vnd.parasolid.transmit.binary",
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "png" | "jpg" | "jpeg" | "zip" | "jt" | "ifc" | "oecz" | "sc" => "application/octet-stream",
        _ => "application/json",
    }
}

#[cfg(target_arch = "wasm32")]
fn download(name: &str, mime: &str, content: &[u8]) -> Result<(), wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(content));
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let document = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
    let a: web_sys::HtmlAnchorElement = document.create_element("a")?.dyn_into()?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    web_sys::Url::revoke_object_url(&url)?;
    Ok(())
}

/// What File › Print prints: the pages offered in the print dialog, each drawn only
/// when it is chosen.
pub struct PrintJob<'a> {
    /// The name of the print job (the project).
    pub title: String,
    /// The pages offered, as the caller counts them (its page indices).
    pub pages: Vec<usize>,
    /// The position in `pages` of the page shown (the dialog's current page).
    pub current: usize,
    /// The SVG of a page of `pages` and its size in mm (Windows).
    pub svg: &'a dyn Fn(usize) -> Result<(String, (f32, f32)), String>,
    /// The PDF of all of `pages` (Linux, macOS).
    pub pdf: &'a dyn Fn() -> Result<Vec<u8>, String>,
    /// The HTML print document of all of `pages` (the browser).
    pub html: &'a dyn Fn() -> Result<String, String>,
}

#[cfg(not(target_arch = "wasm32"))]
mod print;

impl<K> FileIo<K> {
    /// Prints `job`: through the print dialog of the system on the desktop, through the
    /// browser's on the web and where the system has none. A print that fails after the
    /// dialog comes from [`FileIo::poll_failed`].
    pub fn print(&self, ctx: &egui::Context, job: &PrintJob) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (failed, repaint) = (self.failed.clone(), ctx.clone());
            let report: print::Report = Box::new(move |e| {
                if let Ok(mut failed) = failed.lock() {
                    failed.push(e);
                }
                repaint.request_repaint();
            });
            match print::native(job, report)? {
                print::Outcome::Unavailable(why) => log::info!("no print dialog of the system ({why}), printing through the browser"),
                print::Outcome::Started | print::Outcome::Cancelled => return Ok(()),
            }
        }
        let _ = ctx;
        print_html(&(job.html)()?)
    }
}

/// Script added to a print document: opens the print dialog once the page is loaded.
const PRINT_SCRIPT: &str = "<script>window.addEventListener('load', () => setTimeout(() => window.print(), 300));</script>";

/// The HTML document with the print script (before `</body>`, or at the end).
pub fn with_print_script(html: &str) -> String {
    match html.rfind("</body>") {
        Some(i) => format!("{}{PRINT_SCRIPT}{}", &html[..i], &html[i..]),
        None => format!("{html}{PRINT_SCRIPT}"),
    }
}

/// Shows an HTML print document with the print dialog: in a new browser tab (web) or
/// in the default browser through a temporary file (desktop).
pub fn print_html(html: &str) -> Result<(), String> {
    let html = with_print_script(html);
    #[cfg(target_arch = "wasm32")]
    {
        open_in_tab(&html).map_err(|e| format!("{e:?}"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let path = std::env::temp_dir().join(format!("openecraft_print_{stamp}.html"));
        std::fs::write(&path, html).map_err(|e| e.to_string())?;
        let file = path.to_string_lossy().to_string();
        let (program, args) = open_command(&file);
        let status = std::process::Command::new(program).args(args).spawn();
        status.map(|_| ()).map_err(|e| e.to_string())
    }
}

/// Whether the system lays its screens out in points (macOS), not in physical pixels
/// (Windows, X11): the space the windows of the app are compared in.
pub fn screens_in_points() -> bool {
    cfg!(target_os = "macos")
}

/// The command that opens a file with the default application of the system: the
/// browser for the print document, whose script opens the system print dialog.
#[cfg(not(target_arch = "wasm32"))]
fn open_command(file: &str) -> (&'static str, Vec<String>) {
    if cfg!(target_os = "windows") {
        // Not through cmd: it would read `&`, `^` and `%VAR%` of the path.
        ("rundll32", vec!["url.dll,FileProtocolHandler".into(), file.into()])
    } else if cfg!(target_os = "macos") {
        ("open", vec![file.into()])
    } else {
        ("xdg-open", vec![file.into()])
    }
}

#[cfg(target_arch = "wasm32")]
fn open_in_tab(html: &str) -> Result<(), wasm_bindgen::JsValue> {
    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(html));
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type("text/html");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    web_sys::window().ok_or("no window")?.open_with_url_and_target(&url, "_blank")?;
    Ok(())
}

/// The main window has the title bar of the app (the quick access row with minimize,
/// maximize and close) instead of the one of the system: on Windows and Linux. macOS
/// keeps its own, since it resizes a window without a frame only by its frame; the
/// browser has none.
pub const OWN_TITLE_BAR: bool = cfg!(any(target_os = "windows", target_os = "linux"));

/// Sets the title of the window (the browser tab on the web, where eframe does not).
pub fn set_title(ctx: &egui::Context, title: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = ctx;
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            doc.set_title(title);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.to_string()));
}

/// Today's date `YYYY-MM-DD` (UTC).
pub fn today() -> String {
    openecraft_parts::date_from_unix(unix_now())
}

/// A token nobody can guess: 256 bits from the random source of the operating system, as hex
/// (the endpoint for agents; the browser has none, so it gets an empty one).
pub fn random_token() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).expect("no random numbers available");
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
    #[cfg(target_arch = "wasm32")]
    String::new()
}

/// Today's date `YYYY-MM-DD` where the user is (the time zone of the computer or the
/// browser): for the days the user reads, such as the date of a new project.
pub fn local_today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Date and time now, `YYYY-MM-DD HH:MM UTC`.
pub fn now_text() -> String {
    let secs = unix_now();
    format!("{} {:02}:{:02} UTC", openecraft_parts::date_from_unix(secs), secs % 86_400 / 3_600, secs % 3_600 / 60)
}

/// The address of the page the program runs in, without what follows `#`: the web
/// editor's own address for a share link. None on the desktop.
pub fn page_address() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let href = web_sys::window()?.location().href().ok()?;
        Some(href.split('#').next().unwrap_or_default().to_string())
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

fn unix_now() -> u64 {
    unix_millis() / 1000
}

/// Milliseconds since 1970: the system's clock, the browser's in the browser (where std has none).
pub fn unix_millis() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    #[cfg(target_arch = "wasm32")]
    let ms = js_sys::Date::now() as u64;
    ms
}

/// The system the app runs on, for bug reports: operating system with its version and
/// processor on the desktop, the browser's user agent in the browser.
pub fn platform() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    let text = match os_version() {
        Some(version) => format!("{} {version} {} (desktop)", std::env::consts::OS, std::env::consts::ARCH),
        None => format!("{} {} (desktop)", std::env::consts::OS, std::env::consts::ARCH),
    };
    #[cfg(target_arch = "wasm32")]
    let text = format!("web: {}", web_sys::window().and_then(|w| w.navigator().user_agent().ok()).unwrap_or_default());
    text
}

/// The version of Windows with its build (`10.0.18363`; Windows 11 is 10.0.22000 and
/// later), asked of the kernel: `GetVersionEx` answers 6.2 to an app without a manifest.
#[cfg(target_os = "windows")]
fn os_version() -> Option<String> {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    // SAFETY: a zeroed OSVERSIONINFOW with its size set is what RtlGetVersion fills.
    let mut info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
    let status = unsafe { RtlGetVersion(&mut info) };
    (status == 0).then(|| format!("{}.{}.{}", info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber))
}

/// The name of the distribution (`PRETTY_NAME` of `/etc/os-release`).
#[cfg(target_os = "linux")]
fn os_version() -> Option<String> {
    let text = std::fs::read_to_string("/etc/os-release").or_else(|_| std::fs::read_to_string("/usr/lib/os-release")).ok()?;
    os_release_name(&text)
}

/// The version of macOS (`ProductVersion` of `SystemVersion.plist`).
#[cfg(target_os = "macos")]
fn os_version() -> Option<String> {
    plist_product_version(&std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist").ok()?)
}

#[cfg(not(any(target_arch = "wasm32", target_os = "windows", target_os = "linux", target_os = "macos")))]
fn os_version() -> Option<String> {
    None
}

/// `PRETTY_NAME` of an os-release file, without its quotes.
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
fn os_release_name(text: &str) -> Option<String> {
    let value = text.lines().find_map(|l| l.trim().strip_prefix("PRETTY_NAME="))?;
    let value = value.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    (!value.is_empty()).then(|| value.to_string())
}

/// `ProductVersion` of a property list of macOS.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
fn plist_product_version(text: &str) -> Option<String> {
    let after = &text[text.find("<key>ProductVersion</key>")? + "<key>ProductVersion</key>".len()..];
    let start = after.find("<string>")? + "<string>".len();
    let end = after[start..].find("</string>")? + start;
    let value = after[start..end].trim();
    (!value.is_empty()).then(|| value.to_string())
}

/// The legal notice of who runs this web editor (`legal` of `window.OPENECRAFT_SITE`,
/// set in `config.js` beside the page); empty on the desktop, which nobody hosts.
pub fn site_legal() -> openecraft_parts::legal::LegalNotice {
    #[allow(unused_mut)]
    let mut notice = openecraft_parts::legal::LegalNotice::default();
    #[cfg(target_arch = "wasm32")]
    {
        let field = |object: &wasm_bindgen::JsValue, name: &str| js_sys::Reflect::get(object, &wasm_bindgen::JsValue::from_str(name)).ok();
        let legal = web_sys::window().and_then(|w| field(&w, "OPENECRAFT_SITE")).and_then(|site| field(&site, "legal"));
        for (name, _) in openecraft_parts::legal::FIELDS {
            if let Some(value) = legal.as_ref().and_then(|l| field(l, name)).and_then(|v| v.as_string()) {
                notice.set(name, value);
            }
        }
    }
    notice
}

/// The server a web page starts with: the address the user chose (stored), else the
/// one its operator set ([`site_server`]). A stored built-in `default` was never chosen:
/// it was saved before the operator set one.
pub fn site_or_stored(site: Option<String>, stored: Option<String>, default: &str) -> Option<String> {
    match stored {
        Some(url) if site.is_some() && url.trim() == default => site,
        Some(url) => Some(url),
        None => site,
    }
}

/// The address of a server the operator of this web page set (`partsServer` or
/// `projectServer` of `window.OPENECRAFT_SITE` in `config.js`), resolved against the
/// address of the page, so that `/parts` names the parts server of the same host;
/// `None` when it is empty and on the desktop, which nobody hosts.
pub fn site_server(name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window()?;
        let site = js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("OPENECRAFT_SITE")).ok()?;
        let value = js_sys::Reflect::get(&site, &wasm_bindgen::JsValue::from_str(name)).ok()?.as_string()?;
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        let page = window.location().href().ok()?;
        let url = web_sys::Url::new_with_base(value, &page).ok()?.href();
        Some(url.trim_end_matches('/').to_string())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = name;
        None
    }
}

/// A value an application stored with its settings: JSON. The desktop reads RON as
/// well, which the settings were stored as before version 0.1.3; the web page leaves
/// the code for it out, as it made a tenth of its WebAssembly.
pub fn stored<T: serde::de::DeserializeOwned>(text: &str) -> Option<T> {
    stored_as(text, |text| serde_json::from_str(text).ok())
}

/// [`stored`] with the reader of a library for the JSON: the application does not
/// get a second copy of the code that reads a big type.
pub fn stored_as<T: serde::de::DeserializeOwned>(text: &str, json: impl FnOnce(&str) -> Option<T>) -> Option<T> {
    let value = json(text);
    #[cfg(not(target_arch = "wasm32"))]
    let value = value.or_else(|| ron::from_str(text).ok());
    value
}

/// Gets the texts of `lang` if the program lacks them (`openecraft_i18n::loaded`):
/// the web editor is built without the catalogs of the further languages and fetches
/// the one of a language when it is first used (`i18n/<code>.tsv` beside the page);
/// a repaint follows. The desktop has them all.
pub fn load_language(lang: openecraft_i18n::Lang, ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (lang, ctx);
    #[cfg(target_arch = "wasm32")]
    web_language::load(lang, ctx.clone());
}

/// [`load_language`] before a page starts: done when the texts are there (or cannot
/// be had: the page is shown in English).
#[cfg(target_arch = "wasm32")]
pub async fn fetch_language(lang: openecraft_i18n::Lang) {
    web_language::fetch(lang).await;
}

#[cfg(target_arch = "wasm32")]
mod web_language {
    use openecraft_i18n::Lang;
    use std::cell::RefCell;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    thread_local! {
        /// The languages asked for: each is fetched once.
        static ASKED: RefCell<Vec<Lang>> = const { RefCell::new(Vec::new()) };
    }

    fn wanted(lang: Lang) -> bool {
        !openecraft_i18n::loaded(lang) && !ASKED.with_borrow(|a| a.contains(&lang))
    }

    async fn catalog(lang: Lang) -> Option<String> {
        let answer = JsFuture::from(web_sys::window()?.fetch_with_str(&format!("i18n/{}.tsv", lang.code()))).await.ok()?;
        let answer: web_sys::Response = answer.dyn_into().ok()?;
        if !answer.ok() {
            return None;
        }
        JsFuture::from(answer.text().ok()?).await.ok()?.as_string()
    }

    pub async fn fetch(lang: Lang) {
        if !wanted(lang) {
            return;
        }
        ASKED.with_borrow_mut(|a| a.push(lang));
        match catalog(lang).await {
            Some(file) => openecraft_i18n::install(lang, file),
            None => log::warn!("no catalog of the language {}", lang.code()),
        }
    }

    pub fn load(lang: Lang, ctx: egui::Context) {
        if wanted(lang) {
            wasm_bindgen_futures::spawn_local(async move {
                fetch(lang).await;
                ctx.request_repaint();
            });
        }
    }
}

/// The local file system can be searched and written by path (desktop, not the
/// browser).
pub fn has_file_system() -> bool {
    cfg!(not(target_arch = "wasm32"))
}

/// A small setting of this computer that every app reads at once: a file in the local
/// data folder of the apps, which a roaming profile does not carry to other computers
/// and the command line shares (`openecraft_client::places::machine_data_dir`), the
/// browser's local storage.
pub fn read_setting(name: &str) -> Option<Vec<u8>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read(openecraft_client::places::machine_data_dir("OpenECraft")?.join(name)).ok()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let storage = web_sys::window()?.local_storage().ok()??;
        storage.get_item(&format!("OpenECraft/{name}")).ok()?.map(String::into_bytes)
    }
}

/// A random number. The browser's own: the hash seeds of std are the same in every
/// browser that runs the page.
pub fn random() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::hash::{BuildHasher, Hasher};
        std::collections::hash_map::RandomState::new().build_hasher().finish()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let half = || (js_sys::Math::random() * f64::from(u32::MAX)) as u64;
        half() << 32 | half()
    }
}

/// Writes a setting of [`read_setting`]; a failure is logged and returned.
pub fn write_setting(name: &str, value: &[u8]) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(dir) = openecraft_client::places::machine_data_dir("OpenECraft") else {
            return Err(openecraft_i18n::tr_fmt!("Cannot write {}: {}", name, openecraft_i18n::io_error(&std::io::Error::from(std::io::ErrorKind::NotFound))));
        };
        let (path, tmp) = (dir.join(name), dir.join(format!("{name}.{}.tmp", std::process::id())));
        std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&tmp, value)).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| {
            log::error!("Could not write {}: {e}", path.display());
            openecraft_i18n::tr_fmt!("Cannot write {}: {}", path.display(), openecraft_i18n::io_error(&e))
        })
    }
    #[cfg(target_arch = "wasm32")]
    {
        let stored = web_sys::window().and_then(|w| w.local_storage().ok().flatten()).map(|s| s.set_item(&format!("OpenECraft/{name}"), &String::from_utf8_lossy(value)));
        if matches!(stored, Some(Ok(()))) {
            return Ok(());
        }
        log::error!("Could not write {name} to the local storage");
        Err(openecraft_i18n::tr_fmt!("Cannot write {} to the storage of the browser", name))
    }
}

/// Asks for a folder (desktop only).
pub fn pick_folder() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        rfd::FileDialog::new().pick_folder().map(|p| p.display().to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

/// Files in a folder and its subfolders whose path passes `keep`, sorted (desktop only).
pub fn files_in(folder: &str, keep: impl Fn(&str) -> bool) -> Vec<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut out = Vec::new();
        let mut dirs = vec![std::path::PathBuf::from(folder)];
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for e in entries.flatten() {
                let path = e.path();
                if path.is_dir() {
                    dirs.push(path);
                } else if keep(&path.to_string_lossy()) {
                    out.push(path.display().to_string());
                }
            }
        }
        out.sort();
        out
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (folder, keep);
        Vec::new()
    }
}

/// Reads a file by path (desktop only).
pub fn read_file(path: &str) -> Result<Vec<u8>, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read(path).map_err(|e| e.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        Err(format!("{path}: no file system in the browser"))
    }
}

/// Writes a file by path (desktop only).
pub fn write_file(path: &str, content: &[u8]) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::write(path, content).map_err(|e| e.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = content;
        Err(format!("{path}: no file system in the browser"))
    }
}

/// Large values an app keeps between sessions (the autosaved project, the parts
/// database): IndexedDB in the browser, whose local storage holds only about 5 MB, and a
/// file per key in the app's data folder on the desktop. Reading is asynchronous in the
/// browser: values arrive through [`Store::poll`] (on the desktop at once). Writes are
/// queued and done in order; a later value of a key replaces one not yet written.
#[derive(Clone)]
pub struct Store {
    /// Database name (browser) or folder (desktop).
    place: String,
    inbox: Arc<Mutex<Vec<Stored>>>,
    queue: Arc<Mutex<StoreQueue>>,
}

/// A key with its value as read from a [`Store`] (`None`: nothing stored).
pub type Stored = (String, Option<Vec<u8>>);

#[derive(Default)]
struct StoreQueue {
    /// Values to write, each with the key whose last write must have succeeded first.
    pending: Vec<(String, Vec<u8>, Option<String>)>,
    writing: bool,
    /// Result of the last write (it fails e.g. without IndexedDB in a private window).
    last_ok: Option<bool>,
    /// Keys whose last write succeeded.
    stored: Vec<String>,
}

impl Store {
    /// The store of the app `app` (e.g. "OpenECraft").
    pub fn new(app: &str) -> Store {
        #[cfg(not(target_arch = "wasm32"))]
        let place = data_dir(app).join("store").display().to_string();
        #[cfg(target_arch = "wasm32")]
        let place = format!("{app}-store");
        Store::at(place)
    }

    /// A store in the folder (desktop) or IndexedDB database (browser) `place`.
    pub fn at(place: impl Into<String>) -> Store {
        Store { place: place.into(), inbox: Arc::default(), queue: Arc::default() }
    }

    /// Starts reading `key`; the value (`None` if there is none) arrives through
    /// [`Store::poll`].
    pub fn load(&self, ctx: &egui::Context, key: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            let value = std::fs::read(self.path(key)).ok();
            if let Ok(mut inbox) = self.inbox.lock() {
                inbox.push((key.to_string(), value));
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let (store, key, ctx) = (self.clone(), key.to_string(), ctx.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let value = match idb::get(&store.place, &key).await {
                    Ok(v) => v,
                    Err(e) => {
                        log::warn!("Could not read {key} from IndexedDB: {e:?}");
                        None
                    }
                };
                if let Ok(mut inbox) = store.inbox.lock() {
                    inbox.push((key, value));
                }
                ctx.request_repaint();
            });
        }
    }

    /// A value that finished loading: (key, value).
    pub fn poll(&self) -> Option<Stored> {
        let mut inbox = self.inbox.lock().ok()?;
        (!inbox.is_empty()).then(|| inbox.remove(0))
    }

    /// Writes `value` under `key` (in the background in the browser).
    pub fn store(&self, key: &str, value: Vec<u8>) {
        self.queue_write(key, value, None);
    }

    /// Writes `value` under `key` once the value before it of `after` is written; not at
    /// all when that write failed (the quota): a mark that names a copy is never left
    /// beside an older copy.
    pub fn store_after(&self, key: &str, value: Vec<u8>, after: &str) {
        self.queue_write(key, value, Some(after.to_string()));
    }

    fn queue_write(&self, key: &str, value: Vec<u8>, after: Option<String>) {
        let Ok(mut q) = self.queue.lock() else { return };
        q.pending.retain(|(k, _, _)| k != key);
        q.pending.push((key.to_string(), value, after));
        if q.writing {
            return;
        }
        q.writing = true;
        drop(q);
        #[cfg(not(target_arch = "wasm32"))]
        self.write_pending();
        #[cfg(target_arch = "wasm32")]
        {
            let store = self.clone();
            wasm_bindgen_futures::spawn_local(async move { store.write_pending().await });
        }
    }

    /// The last write succeeded. Until then (writes are asynchronous in the browser) the
    /// caller should keep its values elsewhere as well.
    pub fn works(&self) -> bool {
        self.queue.lock().is_ok_and(|q| q.last_ok == Some(true))
    }

    /// The value last given to [`Store::store`] for `key` is written: no write of it
    /// waits, is under way or failed.
    pub fn stored(&self, key: &str) -> bool {
        self.queue.lock().is_ok_and(|q| !q.writing && q.pending.is_empty() && q.stored.iter().any(|k| k == key))
    }

    /// The next value to write; one whose `after` failed is dropped.
    fn next_pending(&self) -> Option<(String, Vec<u8>)> {
        let mut q = self.queue.lock().ok()?;
        loop {
            if q.pending.is_empty() {
                q.writing = false;
                return None;
            }
            let (key, value, after) = q.pending.remove(0);
            if after.is_none_or(|after| q.stored.contains(&after)) {
                return Some((key, value));
            }
        }
    }

    fn written(&self, key: &str, ok: bool) {
        if let Ok(mut q) = self.queue.lock() {
            q.last_ok = Some(ok);
            q.stored.retain(|k| k != key);
            if ok {
                q.stored.push(key.to_string());
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_pending(&self) {
        while let Some((key, value)) = self.next_pending() {
            let path = self.path(&key);
            let tmp = path.with_extension("tmp");
            let result = std::fs::create_dir_all(&self.place).and_then(|()| std::fs::write(&tmp, &value)).and_then(|()| std::fs::rename(&tmp, &path));
            if let Err(e) = &result {
                log::error!("Could not write {}: {e}", path.display());
            }
            self.written(&key, result.is_ok());
        }
    }

    #[cfg(target_arch = "wasm32")]
    async fn write_pending(&self) {
        while let Some((key, value)) = self.next_pending() {
            let result = idb::put(&self.place, &key, &value).await;
            if let Err(e) = &result {
                log::error!("Could not write {key} to IndexedDB: {e:?}");
            }
            self.written(&key, result.is_ok());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn path(&self, key: &str) -> std::path::PathBuf {
        let name: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
        std::path::Path::new(&self.place).join(name)
    }
}

/// Folder for the data of the app `app`, as eframe chooses it for its own storage.
#[cfg(not(target_arch = "wasm32"))]
fn data_dir(app: &str) -> std::path::PathBuf {
    openecraft_client::places::data_dir(app).unwrap_or_else(|| std::env::temp_dir().join(app).join("data"))
}

/// Files and folders opened with the File System Access API (Chromium browsers):
/// the program keeps their handles and writes back to them.
#[cfg(target_arch = "wasm32")]
mod web_files {
    use super::{changed_files, Handle, Write, WriteError};
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    #[wasm_bindgen(inline_js = r#"
export function can_pick() {
  return typeof window.showOpenFilePicker === "function" && typeof window.showDirectoryPicker === "function";
}
export function pick_file(types) {
  return window.showOpenFilePicker({ id: "openecraft-open", types }).then((handles) => handles[0]);
}
export function pick_folder(start) {
  const options = { id: "openecraft-folder" };
  if (start) options.startIn = start;
  return window.showDirectoryPicker(options);
}
export function pick_files() {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.webkitdirectory = true;
    input.style.display = "none";
    const done = (files) => {
      input.remove();
      resolve(files);
    };
    input.addEventListener("change", () => done(Array.from(input.files || [])), { once: true });
    input.addEventListener("cancel", () => done(null), { once: true });
    document.body.appendChild(input);
    input.click();
  });
}
export async function read_handle(handle) {
  const file = await handle.getFile();
  return new Uint8Array(await file.arrayBuffer());
}
export async function list_folder(root) {
  const out = [];
  const walk = async (dir, prefix) => {
    for await (const [name, entry] of dir.entries()) {
      // Hidden files are skipped, but not the journal of a stopped save.
      if (name.startsWith(".") && !(name === ".oecp-save" && entry.kind === "file")) continue;
      if (entry.kind === "directory") await walk(entry, prefix + name + "/");
      else out.push([prefix + name, entry]);
    }
  };
  await walk(root, root.name + "/");
  return out;
}
async function allowed(handle) {
  if ((await handle.queryPermission({ mode: "readwrite" })) === "granted") return;
  if ((await handle.requestPermission({ mode: "readwrite" })) !== "granted") throw new Error("the browser did not allow writing");
}
async function write_to(file, bytes) {
  const out = await file.createWritable();
  await out.write(bytes);
  await out.close();
}
export async function write_file(handle, bytes) {
  await allowed(handle);
  await write_to(handle, bytes);
}
async function folder(root, parts, create) {
  let dir = root;
  for (const part of parts) dir = await dir.getDirectoryHandle(part, { create });
  return dir;
}
export async function allow_folder(root) {
  await allowed(root);
}
export async function read_paths(root, paths) {
  const out = [];
  for (const path of paths) {
    const parts = path.split("/");
    try {
      const file = await (await folder(root, parts.slice(0, -1), false)).getFileHandle(parts[parts.length - 1]);
      out.push(new Uint8Array(await (await file.getFile()).arrayBuffer()));
    } catch (e) {
      if (e.name !== "NotFoundError") throw e;
      out.push(null);
    }
  }
  return out;
}
export async function write_folder(root, paths, contents, removes) {
  for (let i = 0; i < paths.length; i++) {
    const parts = paths[i].split("/");
    const dir = await folder(root, parts.slice(0, -1), true);
    await write_to(await dir.getFileHandle(parts[parts.length - 1], { create: true }), contents[i]);
  }
  for (const path of removes) {
    const parts = path.split("/");
    try {
      await (await folder(root, parts.slice(0, -1), false)).removeEntry(parts[parts.length - 1]);
    } catch (e) {
      if (e.name !== "NotFoundError") throw e;
    }
  }
}
"#)]
    extern "C" {
        pub fn can_pick() -> bool;
        #[wasm_bindgen(catch)]
        pub fn pick_file(types: &JsValue) -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(catch)]
        pub fn pick_folder(start: &JsValue) -> Result<js_sys::Promise, JsValue>;
        pub fn pick_files() -> js_sys::Promise;
        pub fn read_handle(handle: &JsValue) -> js_sys::Promise;
        pub fn list_folder(root: &JsValue) -> js_sys::Promise;
        fn write_file(handle: &JsValue, bytes: &js_sys::Uint8Array) -> js_sys::Promise;
        fn allow_folder(root: &JsValue) -> js_sys::Promise;
        fn read_paths(root: &JsValue, paths: &js_sys::Array) -> js_sys::Promise;
        fn write_folder(root: &JsValue, paths: &js_sys::Array, contents: &js_sys::Array, removes: &js_sys::Array) -> js_sys::Promise;
    }

    thread_local! {
        /// The handles the program was given, by [`Handle`]; released by [`keep_only`].
        static HANDLES: RefCell<Vec<Option<JsValue>>> = const { RefCell::new(Vec::new()) };
    }

    pub fn keep(handle: JsValue) -> Handle {
        HANDLES.with_borrow_mut(|handles| {
            handles.push(Some(handle));
            Handle(handles.len() - 1)
        })
    }

    pub fn get(handle: Handle) -> Option<JsValue> {
        HANDLES.with_borrow(|handles| handles.get(handle.0).cloned().flatten())
    }

    pub fn keep_only(keep: &[Handle]) {
        HANDLES.with_borrow_mut(|handles| {
            for (at, handle) in handles.iter_mut().enumerate() {
                if !keep.contains(&Handle(at)) {
                    *handle = None;
                }
            }
        });
    }

    pub fn name(handle: &JsValue) -> String {
        js_sys::Reflect::get(handle, &"name".into()).ok().and_then(|n| n.as_string()).unwrap_or_default()
    }

    pub fn text(error: JsValue) -> String {
        js_sys::Reflect::get(&error, &"message".into()).ok().and_then(|m| m.as_string()).unwrap_or_else(|| format!("{error:?}"))
    }

    /// The message of a picker that failed; none when the user cancelled it.
    pub fn failure(error: JsValue) -> Option<String> {
        let name = js_sys::Reflect::get(&error, &"name".into()).ok().and_then(|n| n.as_string());
        (name.as_deref() != Some("AbortError")).then(|| text(error))
    }

    pub async fn write(target: &JsValue, write: Write) -> Result<(), WriteError> {
        let failed = |e: JsValue| WriteError::Failed(text(e));
        let done = match &write {
            Write::File(bytes) => write_file(target, &js_sys::Uint8Array::from(&bytes[..])),
            Write::Folder { writes, removes, guards } => {
                JsFuture::from(allow_folder(target)).await.map_err(failed)?;
                // The files as they are now: none may have changed since they were read.
                let wanted: js_sys::Array = guards.iter().map(|guard| JsValue::from(guard.path.as_str())).collect();
                let now = js_sys::Array::from(&JsFuture::from(read_paths(target, &wanted)).await.map_err(failed)?);
                let disk: Vec<(String, Option<Vec<u8>>)> = guards.iter().zip(now.iter()).map(|(guard, content)| (guard.path.clone(), (!content.is_null()).then(|| js_sys::Uint8Array::new(&content).to_vec()))).collect();
                let changed = changed_files(&write, &disk);
                if !changed.is_empty() {
                    return Err(WriteError::Changed(changed));
                }
                let (paths, contents) = (js_sys::Array::new(), js_sys::Array::new());
                for (path, bytes) in writes {
                    paths.push(&path.into());
                    contents.push(&js_sys::Uint8Array::from(&bytes[..]));
                }
                let gone: js_sys::Array = removes.iter().map(|path| JsValue::from(path.as_str())).collect();
                write_folder(target, &paths, &contents, &gone)
            }
        };
        JsFuture::from(done).await.map(|_| ()).map_err(failed)
    }
}

/// The key-value store of [`Store`] in IndexedDB: one object store of byte arrays.
#[cfg(target_arch = "wasm32")]
mod idb {
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};

    const VALUES: &str = "values";

    /// The result of `req` once it succeeded.
    async fn finished(req: &web_sys::IdbRequest) -> Result<JsValue, JsValue> {
        let promise = js_sys::Promise::new(&mut |resolve, reject| {
            req.set_onsuccess(Some(&resolve));
            req.set_onerror(Some(&reject));
        });
        wasm_bindgen_futures::JsFuture::from(promise).await?;
        req.result()
    }

    async fn open(name: &str) -> Result<web_sys::IdbDatabase, JsValue> {
        let factory = web_sys::window().ok_or("no window")?.indexed_db()?.ok_or("no IndexedDB")?;
        let req = factory.open_with_u32(name, 1)?;
        let upgrade = Closure::<dyn FnMut(web_sys::IdbVersionChangeEvent)>::new(|e: web_sys::IdbVersionChangeEvent| {
            let db = e.target().and_then(|t| t.dyn_into::<web_sys::IdbOpenDbRequest>().ok()).and_then(|r| r.result().ok()).and_then(|r| r.dyn_into::<web_sys::IdbDatabase>().ok());
            if let Some(db) = db.filter(|db| !db.object_store_names().contains(VALUES)) {
                if let Err(e) = db.create_object_store(VALUES) {
                    log::error!("Could not create the IndexedDB store: {e:?}");
                }
            }
        });
        req.set_onupgradeneeded(Some(upgrade.as_ref().unchecked_ref()));
        let db = finished(&req).await?;
        drop(upgrade);
        db.dyn_into()
    }

    pub async fn get(name: &str, key: &str) -> Result<Option<Vec<u8>>, JsValue> {
        let db = open(name).await?;
        let req = db.transaction_with_str(VALUES)?.object_store(VALUES)?.get(&JsValue::from_str(key))?;
        let value = finished(&req).await?;
        db.close();
        Ok((!value.is_undefined() && !value.is_null()).then(|| js_sys::Uint8Array::new(&value).to_vec()))
    }

    pub async fn put(name: &str, key: &str, value: &[u8]) -> Result<(), JsValue> {
        let db = open(name).await?;
        let store = db.transaction_with_str_and_mode(VALUES, web_sys::IdbTransactionMode::Readwrite)?.object_store(VALUES)?;
        let req = store.put_with_key(&js_sys::Uint8Array::from(value), &JsValue::from_str(key))?;
        finished(&req).await?;
        db.close();
        Ok(())
    }
}

/// The answer to a search of a [`RoutingWorker`]: its number and the routing found
/// (none: the search failed, the routing is searched here).
pub type Routed = (u64, Option<String>);

/// A worker of the web page with a second instance of the module (`worker.js` beside
/// the page): it searches the 3D routing of a project being opened, which takes
/// seconds for a big one and would stop the page, as a page has one thread. None on
/// the desktop, which has threads, and in a browser without module workers.
pub struct RoutingWorker {
    answers: Arc<Mutex<Vec<Routed>>>,
    failed: Arc<Mutex<bool>>,
    #[cfg(target_arch = "wasm32")]
    web: web_worker::Handle,
}

impl RoutingWorker {
    /// Starts the worker with the module of the page; a repaint follows each answer.
    pub fn start(ctx: &egui::Context) -> Option<RoutingWorker> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            None
        }
        #[cfg(target_arch = "wasm32")]
        {
            let (answers, failed) = (Arc::default(), Arc::default());
            let web = web_worker::start(ctx, Arc::clone(&answers), Arc::clone(&failed))?;
            Some(RoutingWorker { answers, failed, web })
        }
    }

    /// Search number `search`: the routing of `project` (JSON) in the language `lang`;
    /// `example`: the example the project is while nothing was changed in it, whose
    /// routing the page may have from its build (`routing/`).
    pub fn search(&self, search: u64, project: &str, lang: &str, example: Option<&str>) {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (search, project, lang, example);
        #[cfg(target_arch = "wasm32")]
        if self.web.search(search, project, lang, example).is_err() {
            self.fail();
        }
    }

    /// The answers that arrived since the last call.
    pub fn answers(&self) -> Vec<Routed> {
        self.answers.lock().map(|mut a| std::mem::take(&mut *a)).unwrap_or_default()
    }

    /// The worker could not start or stopped: nothing more is searched there.
    pub fn failed(&self) -> bool {
        self.failed.lock().map_or(true, |f| *f)
    }

    #[cfg(target_arch = "wasm32")]
    fn fail(&self) {
        if let Ok(mut f) = self.failed.lock() {
            *f = true;
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web_worker {
    use super::{Jobs, Routed};
    use std::sync::{Arc, Mutex};
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};

    pub struct Handle {
        worker: web_sys::Worker,
        _message: Closure<dyn FnMut(web_sys::MessageEvent)>,
        _error: Closure<dyn FnMut(web_sys::Event)>,
    }

    /// The module and the WebAssembly of the page, as trunk preloads them.
    fn module() -> Option<(String, String)> {
        let doc = web_sys::window()?.document()?;
        let base = doc.base_uri().ok().flatten()?;
        let href = |selector: &str| {
            let href = doc.query_selector(selector).ok().flatten()?.get_attribute("href")?;
            web_sys::Url::new_with_base(&href, &base).ok().map(|u| u.href())
        };
        Some((href("link[rel=modulepreload]")?, href("link[rel=preload][type='application/wasm']")?))
    }

    fn set(target: &js_sys::Object, key: &str, value: &JsValue) -> Result<(), JsValue> {
        js_sys::Reflect::set(target, &JsValue::from_str(key), value).map(|_| ())
    }

    /// A worker with the module of the page: `answer` reads each message with the value of
    /// a key; `fail` runs when the worker cannot load the module or stops on an error.
    fn spawn(ctx: &egui::Context, fail: impl Fn() + Clone + 'static, mut answer: impl FnMut(&dyn Fn(&str) -> JsValue) + 'static) -> Option<Handle> {
        let (module, wasm) = module()?;
        let options = web_sys::WorkerOptions::new();
        options.set_type(web_sys::WorkerType::Module);
        let worker = web_sys::Worker::new_with_options("worker.js", &options).ok()?;
        let message = {
            let (ctx, fail) = (ctx.clone(), fail.clone());
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
                let data = event.data();
                let get = |key: &str| js_sys::Reflect::get(&data, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED);
                if get("failed").is_truthy() {
                    fail();
                    return;
                }
                answer(&get);
                ctx.request_repaint();
            })
        };
        let error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| fail());
        worker.set_onmessage(Some(message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(error.as_ref().unchecked_ref()));
        let init = js_sys::Object::new();
        set(&init, "module", &JsValue::from_str(&module)).ok()?;
        set(&init, "wasm", &JsValue::from_str(&wasm)).ok()?;
        worker.post_message(&init).ok()?;
        Some(Handle { worker, _message: message, _error: error })
    }

    pub fn start(ctx: &egui::Context, answers: Arc<Mutex<Vec<Routed>>>, failed: Arc<Mutex<bool>>) -> Option<Handle> {
        let fail = {
            let ctx = ctx.clone();
            move || {
                if let Ok(mut f) = failed.lock() {
                    *f = true;
                }
                ctx.request_repaint();
            }
        };
        spawn(ctx, fail, move |get| {
            let Some(search) = get("search").as_f64() else { return };
            let routing = get("routing").as_string().filter(|r| !r.is_empty());
            if let Ok(mut a) = answers.lock() {
                a.push((search as u64, routing));
            }
        })
    }

    /// A worker for the jobs of a `JobWorker`: the module of the page, then the jobs; each
    /// answer is kept in `jobs` by its number.
    pub fn start_jobs(ctx: &egui::Context, jobs: Arc<Mutex<Jobs>>) -> Option<Handle> {
        let fail = {
            let (jobs, ctx) = (Arc::clone(&jobs), ctx.clone());
            move || {
                if let Ok(mut j) = jobs.lock() {
                    j.failed = true;
                }
                ctx.request_repaint();
            }
        };
        spawn(ctx, fail, move |get| {
            let Some(job) = get("job").as_f64().map(|j| j as u64) else { return };
            let answer = match get("output").as_string() {
                Some(output) => Ok(output),
                None => Err(get("error").as_string().unwrap_or_default()),
            };
            if let Ok(mut j) = jobs.lock() {
                j.restart |= get("trap").is_truthy();
                j.answer(job, answer);
            }
        })
    }

    impl Handle {
        pub fn run(&self, job: u64, kind: &str, lang: &str, input: &str) -> Result<(), JsValue> {
            let message = js_sys::Object::new();
            set(&message, "job", &JsValue::from_f64(job as f64))?;
            set(&message, "kind", &JsValue::from_str(kind))?;
            set(&message, "lang", &JsValue::from_str(lang))?;
            set(&message, "input", &JsValue::from_str(input))?;
            self.worker.post_message(&message)
        }

        pub fn search(&self, search: u64, project: &str, lang: &str, example: Option<&str>) -> Result<(), JsValue> {
            let job = js_sys::Object::new();
            set(&job, "search", &JsValue::from_f64(search as f64))?;
            set(&job, "project", &JsValue::from_str(project))?;
            set(&job, "lang", &JsValue::from_str(lang))?;
            set(&job, "example", &example.map_or(JsValue::NULL, JsValue::from_str))?;
            self.worker.post_message(&job)
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            // A message on its way finds no handler that is gone.
            self.worker.set_onmessage(None);
            self.worker.set_onerror(None);
            self.worker.terminate();
        }
    }
}

/// The answer of a job of a [`JobWorker`]: its output, or why it failed.
pub type Answer = Result<String, String>;

/// A job for a [`JobWorker`]: its number, kind, language and input.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
struct Job {
    id: u64,
    kind: String,
    lang: String,
    input: String,
}

/// What a [`JobWorker`] was sent and what came back, shared with the handlers of its messages.
#[derive(Default)]
struct Jobs {
    /// The job the worker runs.
    running: Option<u64>,
    /// The job to send next: the newest, one at most.
    queued: Option<Job>,
    /// The job waiting is of another project: the one running is stopped at once.
    urgent: bool,
    answers: std::collections::HashMap<u64, Answer>,
    failed: bool,
    /// A job trapped there: the module is broken (a panic stops it), so the next job starts
    /// a new worker. A job that returned an error leaves it as it is.
    restart: bool,
}

impl Jobs {
    /// `job` is to run next, in place of the one that waited; `replaced`: it is of another
    /// project than the job running.
    fn submit(&mut self, job: Job, replaced: bool) {
        self.queued = Some(job);
        self.urgent |= replaced;
    }

    /// The worker answered job `id`; an answer of a worker stopped since is not kept.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn answer(&mut self, id: u64, answer: Answer) {
        if self.running == Some(id) {
            self.running = None;
            self.answers.insert(id, answer);
        }
    }

    /// The job to send, and whether the worker is stopped first: once it is free, or at once
    /// when the job waiting is of another project. A job of an earlier state of the same
    /// project ends first: each job builds the analysis anew, so one stopped for every
    /// newer one would never end while edits come quicker than a check.
    fn next(&mut self) -> Option<(Job, bool)> {
        self.queued.as_ref()?;
        let stop = match self.running {
            None => false,
            Some(_) if self.urgent => true,
            Some(_) => return None,
        };
        let job = self.queued.take()?;
        self.urgent = false;
        self.running = Some(job.id);
        Some((job, stop))
    }

    /// A job waits for the worker.
    fn waiting(&self) -> bool {
        self.queued.is_some()
    }

    fn knows(&self, id: u64) -> bool {
        self.running == Some(id) || self.queued.as_ref().is_some_and(|j| j.id == id) || self.answers.contains_key(&id)
    }

    fn clear(&mut self) {
        self.running = None;
        self.queued = None;
        self.urgent = false;
        self.answers.clear();
        self.restart = false;
    }
}

/// A worker of the web page with a second instance of the module (`worker.js` beside the
/// page) that runs jobs of a named kind on a text input (`openecraft_session::worker`):
/// the checks of the project, which would stop the page, as a page has one thread. It
/// runs one job at a time and keeps its module from job to job: a job sent while another
/// runs waits, a newer one in its place, until it ends; a job of another project stops the
/// worker, and a new one (its module from the cache) runs it. It is started by the first job;
/// [`JobWorker::cancel`] and a trap stop it too. None on the desktop, which has threads.
pub struct JobWorker {
    jobs: Arc<Mutex<Jobs>>,
    #[cfg(target_arch = "wasm32")]
    ctx: egui::Context,
    #[cfg(target_arch = "wasm32")]
    web: Option<web_worker::Handle>,
}

impl JobWorker {
    /// A worker for the jobs of the page, started by the first one; a repaint follows each answer.
    pub fn new(ctx: &egui::Context) -> Option<JobWorker> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            None
        }
        #[cfg(target_arch = "wasm32")]
        {
            Some(JobWorker { jobs: Arc::default(), ctx: ctx.clone(), web: None })
        }
    }

    /// Sends job number `job` of kind `kind` with its input; `lang`: the code of the language
    /// of its texts, whose catalog the worker fetches if its module lacks it; `replaced`: the
    /// job is of another project than the jobs before. While the worker runs another job
    /// (of an earlier state) it waits ([`JobWorker::poll`]).
    pub fn run(&mut self, job: u64, kind: &str, lang: &str, input: &str, replaced: bool) {
        let job = Job { id: job, kind: kind.into(), lang: lang.into(), input: input.into() };
        if let Ok(mut j) = self.jobs.lock() {
            j.submit(job, replaced);
        }
        self.poll();
    }

    /// Sends the job that waited once the worker is free or the job it runs is to stop.
    pub fn poll(&mut self) {
        let next = self.jobs.lock().ok().and_then(|mut j| j.next());
        if let Some((job, stop)) = next {
            self.post(job, stop);
        }
    }

    /// A job waits for the worker: the front end polls again soon.
    pub fn waiting(&self) -> bool {
        self.jobs.lock().is_ok_and(|j| j.waiting())
    }

    fn post(&mut self, job: Job, stop: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (job, stop);
        #[cfg(target_arch = "wasm32")]
        {
            if self.jobs.lock().is_ok_and(|mut j| std::mem::take(&mut j.restart)) || stop {
                // Dropping the handle terminates the worker.
                self.web = None;
            }
            if self.web.is_none() {
                self.web = web_worker::start_jobs(&self.ctx, Arc::clone(&self.jobs));
            }
            let sent = self.web.as_ref().is_some_and(|web| web.run(job.id, &job.kind, &job.lang, &job.input).is_ok());
            if !sent {
                if let Ok(mut j) = self.jobs.lock() {
                    j.failed = true;
                }
            }
        }
    }

    /// The answer to job `job` once it is there; once.
    pub fn take(&self, job: u64) -> Option<Answer> {
        self.jobs.lock().ok()?.answers.remove(&job)
    }

    /// Job `job` was sent and is running, waiting or answered: not lost to a [`JobWorker::cancel`].
    pub fn knows(&self, job: u64) -> bool {
        self.jobs.lock().is_ok_and(|j| j.knows(job))
    }

    /// Drops the answers to the other jobs than `job` (of an earlier state).
    pub fn keep_only(&self, job: Option<u64>) {
        if let Ok(mut j) = self.jobs.lock() {
            j.answers.retain(|k, _| Some(*k) == job);
        }
    }

    /// Stops the worker at once with the job it runs; the next job starts a new one.
    pub fn cancel(&mut self) {
        if let Ok(mut j) = self.jobs.lock() {
            j.clear();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.web = None;
        }
    }

    /// The worker could not start or stopped: nothing more runs there.
    pub fn failed(&self) -> bool {
        self.jobs.lock().map_or(true, |j| j.failed)
    }
}

/// File name without directories, for window titles.
pub fn short_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The monitors the system lists, as `[x, y, width, height]` in pixels (Windows only so
/// far; elsewhere and in the browser none: the editor then has the monitor of its main
/// window as the only one).
pub fn monitors() -> Vec<[i32; 4]> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::{LPARAM, RECT};
        use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
        unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> i32 {
            let r = unsafe { &*r };
            unsafe { &mut *(out as *mut Vec<[i32; 4]>) }.push([r.left, r.top, r.right - r.left, r.bottom - r.top]);
            1
        }
        let mut out: Vec<[i32; 4]> = Vec::new();
        unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut out as *mut _ as LPARAM) };
        out
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

/// A folder of the app's data for `name` (desktop only; the browser keeps one setup).
pub fn data_folder(name: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dir = data_dir("OpenECraft").join(name);
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir.display().to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = name;
        None
    }
}

/// What came back from an [`OpfsWorker`], shared with the handler of its messages.
#[derive(Default)]
struct Opfs {
    answers: Vec<mirror::Answer>,
    /// The locks asked for, by the path of the folder as [`mirror::wire`] spells it.
    locks: std::collections::HashMap<String, FolderLock>,
    /// Why the worker stopped (it could not start, or failed): it makes nothing any more.
    stopped: Option<String>,
}

/// The lock of a folder as the worker answered last.
#[derive(Default)]
struct FolderLock {
    /// Locks and unlocks the worker has not answered yet.
    asked: u32,
    held: bool,
}

/// A load for the worker: the mirror, the folder as [`mirror::wire`] spells it and the
/// last change handed out, as of which the worker reads it ([`MirrorFs::handed`]).
#[derive(Debug, PartialEq, Eq)]
struct LoadRequest {
    mirror: u64,
    path: String,
    handed: u64,
}

impl Opfs {
    /// A lock or unlock of the folder `path` is on its way to the worker, which answers each.
    fn ask(&mut self, path: String) {
        self.locks.entry(path).or_default().asked += 1;
    }

    /// The worker answered a lock or unlock of `path`.
    #[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
    fn locked(&mut self, path: String, held: bool) {
        let lock = self.locks.entry(path).or_default();
        lock.asked = lock.asked.saturating_sub(1);
        lock.held = held;
    }

    /// Whether the worker holds the folder `path`; none while an answer is missing: one
    /// before it may be about a lock given back since.
    fn held(&self, path: &str) -> Option<bool> {
        self.locks.get(path).filter(|l| l.asked == 0).map(|l| l.held)
    }

    /// The changes of `mirror` since the last call, encoded for the worker; none without
    /// changes. A batch that cannot go to the worker fails the mirror at the first change
    /// not confirmed (a barrier handed out before is not passed), which then refuses every
    /// later one (the editor turns read-only).
    fn batch(&self, mirror: &MirrorFs) -> Option<Vec<u8>> {
        let batch = mirror.take();
        if batch.changes.is_empty() {
            return None;
        }
        let why = match (&self.stopped, batch.encode()) {
            (None, Ok(data)) => return Some(data),
            (Some(why), _) => why.clone(),
            (None, Err(e)) => e.to_string(),
        };
        mirror.fail(batch.mirror, (mirror.confirmed() + 1).min(batch.first), &why);
        None
    }

    /// The load of `folder` for `mirror`. The worker makes batches and loads in the order
    /// they are sent, so it reads the folder after every change handed out before: the
    /// snapshot is as of [`MirrorFs::handed`], also after a load gave the mirror a new id.
    /// Refused once the worker stopped, failing the mirror: the changes handed out may
    /// never have reached it, and a snapshot without them would drop them unnoticed.
    fn load(&self, mirror: &MirrorFs, folder: &Path) -> std::io::Result<LoadRequest> {
        if let Some(why) = &self.stopped {
            mirror.fail(mirror.id(), mirror.confirmed() + 1, why);
            return Err(std::io::Error::other(why.clone()));
        }
        Ok(LoadRequest { mirror: mirror.id(), path: mirror::wire(folder)?, handed: mirror.handed() })
    }

    /// Passes the answers that arrived to `mirror` ([`MirrorFs::answer`]) and returns the
    /// loads answered. After the worker stopped, the changes handed out and not confirmed
    /// fail the mirror.
    fn deliver(&mut self, mirror: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
        let loads = self.answers.drain(..).filter_map(|a| mirror.answer(a)).collect();
        if let Some(why) = &self.stopped {
            mirror.fail(mirror.id(), mirror.confirmed() + 1, why);
        }
        loads
    }
}

/// The address of `opfs.js` of the build `build` (`OPENECRAFT_BUILD_ID`): the build in the
/// query, so that no cache in between hands the page the worker of another build (`opfs.js` is
/// not content-hashed; a worker before the record of its write times would leave the times of
/// the open cache's stamps unmoved, plan 3.30). A build without an ID keeps no open cache.
fn opfs_script(build: Option<&str>) -> String {
    match build.map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => {
            let id: String = id.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            format!("opfs.js?build={id}")
        }
        None => "opfs.js".to_string(),
    }
}

/// The worker of the browser's private file system (`opfs.js` beside the page; roadmap
/// 3.30, `docs/roadmap/plans/3-30-opfs.md`): it makes the changes of a [`MirrorFs`] on the
/// disk of the page's origin, reads a folder back for [`MirrorFs::load`] and holds the
/// Web Lock of a project folder, so that two tabs never write one folder. The page hands
/// it the changes after every frame that logged some ([`OpfsWorker::send`]) and passes its
/// answers on with [`OpfsWorker::poll`]. One load at a time per mirror: a load gives the
/// mirror a new id, and the answer of a second load asked for before it is ignored. None
/// on the desktop, which writes its files itself.
pub struct OpfsWorker {
    state: Arc<Mutex<Opfs>>,
    #[cfg(target_arch = "wasm32")]
    web: opfs_worker::Handle,
}

impl OpfsWorker {
    /// Starts `opfs.js` beside the page; a repaint follows each answer.
    pub fn start(ctx: &egui::Context) -> Option<OpfsWorker> {
        OpfsWorker::start_at(ctx, &opfs_script(option_env!("OPENECRAFT_BUILD_ID")))
    }

    /// Starts the worker of the script at `url`.
    pub fn start_at(ctx: &egui::Context, url: &str) -> Option<OpfsWorker> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (ctx, url);
            None
        }
        #[cfg(target_arch = "wasm32")]
        {
            let state = Arc::default();
            let web = opfs_worker::start(ctx, url, Arc::clone(&state))?;
            Some(OpfsWorker { state, web })
        }
    }

    /// Hands the changes `mirror` logged since the last call to the worker.
    pub fn send(&self, mirror: &MirrorFs) {
        let Some(data) = self.state.lock().ok().and_then(|s| s.batch(mirror)) else { return };
        #[cfg(not(target_arch = "wasm32"))]
        let _ = data;
        #[cfg(target_arch = "wasm32")]
        if let Err(e) = self.web.batch(&data) {
            self.stop(&format!("{e:?}"));
        }
    }

    /// Passes the answers of the worker to `mirror`; the folders loaded since the last
    /// call, each with whether the mirror took it.
    pub fn poll(&self, mirror: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
        self.state.lock().map(|mut s| s.deliver(mirror)).unwrap_or_default()
    }

    /// Asks for the folder `folder` (made if missing) as the disk holds it, for `mirror`:
    /// [`OpfsWorker::poll`] answers it once the changes sent before are made.
    pub fn load(&self, mirror: &MirrorFs, folder: &Path) -> std::io::Result<()> {
        let request = self.state.lock().unwrap_or_else(|e| e.into_inner()).load(mirror, folder)?;
        #[cfg(not(target_arch = "wasm32"))]
        let _ = request;
        #[cfg(target_arch = "wasm32")]
        self.web.load(&request).map_err(|e| std::io::Error::other(format!("{e:?}")))?;
        Ok(())
    }

    /// Asks for the lock of the folder `folder`, which the worker holds until
    /// [`OpfsWorker::unlock`] or the page closes; [`OpfsWorker::held`] answers.
    pub fn lock(&self, folder: &Path) -> std::io::Result<()> {
        let path = mirror::wire(folder)?;
        #[cfg(target_arch = "wasm32")]
        self.web.lock(&path, true).map_err(|e| std::io::Error::other(format!("{e:?}")))?;
        self.state.lock().unwrap_or_else(|e| e.into_inner()).ask(path);
        Ok(())
    }

    /// Gives the lock of `folder` back, for another tab; a folder locked twice is held until
    /// the second unlock.
    pub fn unlock(&self, folder: &Path) {
        let Ok(path) = mirror::wire(folder) else { return };
        #[cfg(target_arch = "wasm32")]
        if self.web.lock(&path, false).is_err() {
            return;
        }
        self.state.lock().unwrap_or_else(|e| e.into_inner()).ask(path);
    }

    /// Whether the page has the lock of `folder` (false: another tab holds it, the folder
    /// is opened read-only, or it was given back); none until the worker answered every
    /// [`OpfsWorker::lock`] and [`OpfsWorker::unlock`] of it.
    pub fn held(&self, folder: &Path) -> Option<bool> {
        let path = mirror::wire(folder).ok()?;
        self.state.lock().ok()?.held(&path)
    }

    /// Why the worker stopped: it makes no change any more.
    pub fn stopped(&self) -> Option<String> {
        self.state.lock().map_or(Some(String::new()), |s| s.stopped.clone())
    }

    #[cfg(target_arch = "wasm32")]
    fn stop(&self, why: &str) {
        if let Ok(mut s) = self.state.lock() {
            s.stopped.get_or_insert_with(|| why.to_string());
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod opfs_worker {
    use super::{mirror, LoadRequest, Opfs};
    use std::sync::{Arc, Mutex};
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};

    pub struct Handle {
        worker: web_sys::Worker,
        _message: Closure<dyn FnMut(web_sys::MessageEvent)>,
        _error: Closure<dyn FnMut(web_sys::Event)>,
    }

    fn set(target: &js_sys::Object, key: &str, value: &JsValue) -> Result<(), JsValue> {
        js_sys::Reflect::set(target, &JsValue::from_str(key), value).map(|_| ())
    }

    /// An answer of `opfs.js` (its header names them).
    fn answer(data: &JsValue, state: &mut Opfs) {
        let get = |key: &str| js_sys::Reflect::get(data, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED);
        let big = |key: &str| u64::try_from(get(key)).ok();
        if let Some(path) = get("lock").as_string() {
            state.locked(path, get("held").is_truthy());
            return;
        }
        if let Some(why) = get("error").as_string().filter(|_| get("mirror").is_undefined()) {
            state.stopped.get_or_insert(why);
            return;
        }
        let Some(mirror) = big("mirror") else { return };
        let answer = if let Some(path) = get("load").as_string() {
            match get("snapshot").dyn_into::<js_sys::ArrayBuffer>() {
                Ok(buffer) => mirror::Answer::Loaded { mirror, path: path.into(), as_of: big("as_of").unwrap_or(0), snapshot: js_sys::Uint8Array::new(&buffer).to_vec() },
                Err(_) => mirror::Answer::NotLoaded { mirror, path: path.into(), message: get("error").as_string().unwrap_or_default() },
            }
        } else if let Some(number) = big("failed") {
            mirror::Answer::Failed { mirror, number, message: get("message").as_string().unwrap_or_default() }
        } else if let Some(last) = big("done") {
            mirror::Answer::Done { mirror, last }
        } else {
            return;
        };
        state.answers.push(answer);
    }

    pub fn start(ctx: &egui::Context, url: &str, state: Arc<Mutex<Opfs>>) -> Option<Handle> {
        let worker = web_sys::Worker::new(url).ok()?;
        let message = {
            let (ctx, state) = (ctx.clone(), Arc::clone(&state));
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
                if let Ok(mut s) = state.lock() {
                    answer(&event.data(), &mut s);
                }
                ctx.request_repaint();
            })
        };
        let error = {
            let ctx = ctx.clone();
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
                if let Ok(mut s) = state.lock() {
                    s.stopped.get_or_insert_with(|| "the worker of the private file system stopped".to_string());
                }
                ctx.request_repaint();
            })
        };
        worker.set_onmessage(Some(message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(error.as_ref().unchecked_ref()));
        Some(Handle { worker, _message: message, _error: error })
    }

    impl Handle {
        /// Sends an encoded batch; its buffer is transferred, not copied.
        pub fn batch(&self, data: &[u8]) -> Result<(), JsValue> {
            let buffer = js_sys::Uint8Array::from(data).buffer();
            let message = js_sys::Object::new();
            set(&message, "batch", &buffer)?;
            self.worker.post_message_with_transfer(&message, &js_sys::Array::of1(&buffer))
        }

        /// Asks for a snapshot with the times of its files (`timed`, version 3); a worker
        /// before them sends version 1, which the page reads too. `opfs.js` is not
        /// content-hashed, so a page and its worker can come from different builds: a
        /// page of an earlier build does not ask and gets version 1 as well.
        pub fn load(&self, request: &LoadRequest) -> Result<(), JsValue> {
            let message = js_sys::Object::new();
            set(&message, "mirror", &JsValue::from(request.mirror))?;
            set(&message, "timed", &JsValue::TRUE)?;
            set(&message, "load", &JsValue::from_str(&request.path))?;
            set(&message, "handed", &JsValue::from(request.handed))?;
            self.worker.post_message(&message)
        }

        /// Asks for the lock of the folder `path` (`take`) or gives it back.
        pub fn lock(&self, path: &str, take: bool) -> Result<(), JsValue> {
            let message = js_sys::Object::new();
            set(&message, if take { "lock" } else { "unlock" }, &JsValue::from_str(path))?;
            self.worker.post_message(&message)
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            // The worker makes the batches sent before and then ends with its locks; its
            // answers find no handler.
            self.worker.set_onmessage(None);
            self.worker.set_onerror(None);
            let message = js_sys::Object::new();
            if set(&message, "end", &JsValue::TRUE).and_then(|()| self.worker.post_message(&message)).is_err() {
                self.worker.terminate();
            }
        }
    }
}

#[cfg(test)]
mod tests;
