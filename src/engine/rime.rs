//! Simplified Chinese conversion with `librime`, opened at run time. This is
//! the only file with its C interface. Nothing is learned or stored.

use crate::packs::PackError;
use libloading::Library;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::mem::{offset_of, size_of, transmute};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Schema in the Chinese pack.
const SCHEMA: &CStr = c"mindskiboard_pinyin";

/// Positions in `RimeApi` after `data_size` (rime_api.h, librime 1.19.0).
mod slot {
    pub const SETUP: usize = 0;
    pub const INITIALIZE: usize = 2;
    pub const FINALIZE: usize = 3;
    pub const CREATE_SESSION: usize = 13;
    pub const DESTROY_SESSION: usize = 15;
    pub const CLEAR_COMPOSITION: usize = 20;
    pub const GET_COMMIT: usize = 21;
    pub const FREE_COMMIT: usize = 22;
    pub const GET_CONTEXT: usize = 23;
    pub const FREE_CONTEXT: usize = 24;
    pub const SELECT_SCHEMA: usize = 34;
    pub const SELECT_CANDIDATE: usize = 71;
    pub const LIST_BEGIN: usize = 75;
    pub const LIST_NEXT: usize = 76;
    pub const LIST_END: usize = 77;
    pub const SET_INPUT: usize = 89;
    pub const SET_LOG_HANDLER: usize = 100;
    pub const COUNT: usize = 101;
    pub const USED: [usize; 17] = [
        SETUP,
        INITIALIZE,
        FINALIZE,
        CREATE_SESSION,
        DESTROY_SESSION,
        CLEAR_COMPOSITION,
        GET_COMMIT,
        FREE_COMMIT,
        GET_CONTEXT,
        FREE_CONTEXT,
        SELECT_SCHEMA,
        SELECT_CANDIDATE,
        LIST_BEGIN,
        LIST_NEXT,
        LIST_END,
        SET_INPUT,
        SET_LOG_HANDLER,
    ];
}

#[repr(C)]
struct RawApi {
    data_size: c_int,
    entries: [*const c_void; slot::COUNT],
}

#[repr(C)]
struct Traits {
    data_size: c_int,
    shared_data_dir: *const c_char,
    user_data_dir: *const c_char,
    distribution_name: *const c_char,
    distribution_code_name: *const c_char,
    distribution_version: *const c_char,
    app_name: *const c_char,
    modules: *const *const c_char,
    min_log_level: c_int,
    log_dir: *const c_char,
    prebuilt_data_dir: *const c_char,
    staging_dir: *const c_char,
}

#[repr(C)]
struct CandidateIterator {
    ptr: *mut c_void,
    index: c_int,
    text: *mut c_char,
    comment: *mut c_char,
    reserved: *mut c_void,
}

#[repr(C)]
struct Commit {
    data_size: c_int,
    text: *mut c_char,
}

#[repr(C)]
struct Composition {
    length: c_int,
    cursor_pos: c_int,
    sel_start: c_int,
    sel_end: c_int,
    preedit: *mut c_char,
}

#[repr(C)]
struct Menu {
    page_size: c_int,
    page_no: c_int,
    is_last_page: c_int,
    highlighted: c_int,
    num_candidates: c_int,
    candidates: *mut c_void,
    select_keys: *mut c_char,
}

#[repr(C)]
struct Context {
    data_size: c_int,
    composition: Composition,
    menu: Menu,
    commit_text_preview: *mut c_char,
    select_labels: *mut *mut c_char,
}

// Sizes and offsets printed by a C program built with the pinned header (64-bit).
const _: () = {
    assert!(size_of::<RawApi>() == 816);
    assert!(size_of::<Traits>() == 96);
    assert!(size_of::<CandidateIterator>() == 40);
    assert!(size_of::<Commit>() == 16);
    assert!(size_of::<Context>() == 88);
    assert!(offset_of!(Context, composition) == 8);
    assert!(offset_of!(Context, menu) == 32);
    assert!(offset_of!(Context, commit_text_preview) == 72);
};

/// `data_size` of a versioned struct: its size without that field.
const fn data_size<T>() -> c_int {
    (size_of::<T>() - size_of::<c_int>()) as c_int
}

type Session = usize;
type LogHandler = unsafe extern "C" fn(*mut c_void, c_int, *const c_char, c_int, *const c_char);

/// The functions used here.
struct Api {
    setup: unsafe extern "C" fn(*const Traits),
    initialize: unsafe extern "C" fn(*const Traits),
    finalize: unsafe extern "C" fn(),
    create_session: unsafe extern "C" fn() -> Session,
    destroy_session: unsafe extern "C" fn(Session) -> c_int,
    clear_composition: unsafe extern "C" fn(Session),
    get_commit: unsafe extern "C" fn(Session, *mut Commit) -> c_int,
    free_commit: unsafe extern "C" fn(*mut Commit) -> c_int,
    get_context: unsafe extern "C" fn(Session, *mut Context) -> c_int,
    free_context: unsafe extern "C" fn(*mut Context) -> c_int,
    select_schema: unsafe extern "C" fn(Session, *const c_char) -> c_int,
    select_candidate: unsafe extern "C" fn(Session, usize) -> c_int,
    list_begin: unsafe extern "C" fn(Session, *mut CandidateIterator) -> c_int,
    list_next: unsafe extern "C" fn(*mut CandidateIterator) -> c_int,
    list_end: unsafe extern "C" fn(*mut CandidateIterator),
    set_input: unsafe extern "C" fn(Session, *const c_char) -> c_int,
    set_log_handler: unsafe extern "C" fn(LogHandler, *mut c_void),
    /// Keeps the library mapped for the life of the process.
    _library: Library,
}

static API: OnceLock<Api> = OnceLock::new();
/// librime has one global state, so only one `Rime` may exist.
static ALIVE: AtomicBool = AtomicBool::new(false);

/// librime could write typed text to its log: every message is dropped.
unsafe extern "C" fn discard_log(
    _: *mut c_void,
    _: c_int,
    _: *const c_char,
    _: c_int,
    _: *const c_char,
) {
}

#[expect(
    clippy::missing_transmute_annotations,
    reason = "the target type is the field's, written in `Api`"
)]
fn load(path: &Path) -> Result<Api, PackError> {
    // SAFETY: `path` is the full path of the librime build shipped with the
    // app; its initializers have no requirements.
    let library = unsafe { Library::new(path) }.map_err(|_| PackError::Failed)?;
    // SAFETY: the signature is the one in rime_api.h.
    let raw = unsafe {
        let get_api: libloading::Symbol<unsafe extern "C" fn() -> *const RawApi> = library
            .get(b"rime_get_api\0")
            .map_err(|_| PackError::Failed)?;
        get_api()
    };
    // SAFETY: librime returns a static table (or null) that starts with its
    // size. Older builds have a shorter table: refuse it before reading more.
    let entries = unsafe {
        if raw.is_null() || (*raw).data_size < data_size::<RawApi>() {
            return Err(PackError::Failed);
        }
        &(*raw).entries
    };
    // Entries not used here may be null.
    if slot::USED.iter().any(|slot| entries[*slot].is_null()) {
        return Err(PackError::Failed);
    }
    // SAFETY: the entries are not null, and each field's type is the signature
    // of its slot in rime_api.h of librime 1.19.0 (`Bool` is int, and
    // `RimeSessionId` is uintptr_t).
    unsafe {
        Ok(Api {
            setup: transmute::<*const c_void, _>(entries[slot::SETUP]),
            initialize: transmute::<*const c_void, _>(entries[slot::INITIALIZE]),
            finalize: transmute::<*const c_void, _>(entries[slot::FINALIZE]),
            create_session: transmute::<*const c_void, _>(entries[slot::CREATE_SESSION]),
            destroy_session: transmute::<*const c_void, _>(entries[slot::DESTROY_SESSION]),
            clear_composition: transmute::<*const c_void, _>(entries[slot::CLEAR_COMPOSITION]),
            get_commit: transmute::<*const c_void, _>(entries[slot::GET_COMMIT]),
            free_commit: transmute::<*const c_void, _>(entries[slot::FREE_COMMIT]),
            get_context: transmute::<*const c_void, _>(entries[slot::GET_CONTEXT]),
            free_context: transmute::<*const c_void, _>(entries[slot::FREE_CONTEXT]),
            select_schema: transmute::<*const c_void, _>(entries[slot::SELECT_SCHEMA]),
            select_candidate: transmute::<*const c_void, _>(entries[slot::SELECT_CANDIDATE]),
            list_begin: transmute::<*const c_void, _>(entries[slot::LIST_BEGIN]),
            list_next: transmute::<*const c_void, _>(entries[slot::LIST_NEXT]),
            list_end: transmute::<*const c_void, _>(entries[slot::LIST_END]),
            set_input: transmute::<*const c_void, _>(entries[slot::SET_INPUT]),
            set_log_handler: transmute::<*const c_void, _>(entries[slot::SET_LOG_HANDLER]),
            _library: library,
        })
    }
}

fn c_path(path: &Path) -> Result<CString, PackError> {
    let text = path.to_str().ok_or(PackError::Failed)?;
    CString::new(text).map_err(|_| PackError::Failed)
}

/// Copies a C string from librime; `None` for null.
///
/// # Safety
/// `text` is null or a NUL-terminated string that stays valid for the call.
unsafe fn copy(text: *const c_char) -> Option<String> {
    // SAFETY: not null; the caller guarantees the rest.
    (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    })
}

/// Releases `ALIVE` when opening fails or the `Rime` is gone.
struct Alive;

impl Drop for Alive {
    fn drop(&mut self) {
        ALIVE.store(false, Ordering::Release);
    }
}

pub struct Rime {
    api: &'static Api,
    session: Session,
    /// Input and texts of the last `candidates`, until a selection.
    input: String,
    texts: Vec<String>,
    /// Released after `Drop for Rime` has finalized librime.
    _alive: Alive,
}

impl Rime {
    /// `shared` is the Chinese pack; `user` a folder that librime may write to.
    pub fn open(library: &Path, shared: &Path, user: &Path) -> Result<Self, PackError> {
        if !library.exists() {
            return Err(PackError::Missing);
        }
        if ALIVE.swap(true, Ordering::Acquire) {
            return Err(PackError::Failed);
        }
        let alive = Alive;
        let api = match API.get() {
            Some(api) => api,
            None => {
                let api = load(library)?;
                API.get_or_init(|| api)
            }
        };
        std::fs::create_dir_all(user).map_err(|_| PackError::Failed)?;
        let build = c_path(&shared.join("build"))?;
        let (shared, user) = (c_path(shared)?, c_path(user)?);
        let traits = Traits {
            data_size: data_size::<Traits>(),
            shared_data_dir: shared.as_ptr(),
            user_data_dir: user.as_ptr(),
            distribution_name: c"MindsKiBoard".as_ptr(),
            distribution_code_name: c"MindsKiBoard".as_ptr(),
            distribution_version: c"1".as_ptr(),
            app_name: c"rime.mindskiboard".as_ptr(),
            modules: null(),
            min_log_level: 3,
            log_dir: c"".as_ptr(),
            prebuilt_data_dir: build.as_ptr(),
            // By default this is a folder in `user`, which librime prefers to
            // the checked pack.
            staging_dir: build.as_ptr(),
        };
        // SAFETY: `ALIVE` gives this call the only use of librime. The strings
        // in `traits` outlive both calls, and librime copies them.
        let session = unsafe {
            (api.set_log_handler)(discard_log, null_mut());
            (api.setup)(&traits);
            (api.initialize)(&traits);
            (api.create_session)()
        };
        // From here on, dropping it finalizes librime.
        let mut rime = Self {
            api,
            session,
            input: String::new(),
            texts: Vec::new(),
            _alive: alive,
        };
        // SAFETY: a live session and a static string.
        let ready = session != 0 && unsafe { (api.select_schema)(session, SCHEMA.as_ptr()) } != 0;
        // A schema without its dictionary is selected but answers nothing.
        if !ready || rime.candidates("a", 1).is_empty() {
            return Err(PackError::Failed);
        }
        rime.clear();
        Ok(rime)
    }

    /// Candidates for `pinyin`, best first: one sentence, then words for its
    /// start.
    pub fn candidates(&mut self, pinyin: &str, limit: usize) -> Vec<String> {
        self.clear();
        let Ok(input) = CString::new(pinyin) else {
            return Vec::new();
        };
        let mut list = CandidateIterator {
            ptr: null_mut(),
            index: 0,
            text: null_mut(),
            comment: null_mut(),
            reserved: null_mut(),
        };
        // SAFETY: the session is live, `input` outlives the call, and `list` is
        // used only between a successful begin and its end.
        unsafe {
            (self.api.set_input)(self.session, input.as_ptr());
            if (self.api.list_begin)(self.session, &mut list) != 0 {
                while self.texts.len() < limit && (self.api.list_next)(&mut list) != 0 {
                    self.texts.push(copy(list.text).unwrap_or_default());
                }
                (self.api.list_end)(&mut list);
            }
        }
        self.input = pinyin.to_owned();
        self.texts.clone()
    }

    /// Selects from the last `candidates`; returns the text and letters used.
    pub fn select(&mut self, index: usize) -> Option<(String, usize)> {
        let text = std::mem::take(&mut self.texts).into_iter().nth(index)?;
        let mut commit = Commit {
            data_size: data_size::<Commit>(),
            text: null_mut(),
        };
        // SAFETY: the session is live, and `commit` has the size it states. It
        // is freed only after librime filled it.
        unsafe {
            if (self.api.select_candidate)(self.session, index) == 0 {
                return None;
            }
            // A commit means that the candidate used the whole input.
            if (self.api.get_commit)(self.session, &mut commit) != 0 {
                (self.api.free_commit)(&mut commit);
                return Some((text, self.input.len()));
            }
        }
        let (preedit, start) = self.preedit()?;
        let used = used_letters(&self.input, &preedit, start).filter(|used| *used > 0)?;
        Some((text, used))
    }

    /// The composition text and where its unselected part starts.
    fn preedit(&self) -> Option<(String, usize)> {
        let mut context = Context {
            data_size: data_size::<Context>(),
            composition: Composition {
                length: 0,
                cursor_pos: 0,
                sel_start: 0,
                sel_end: 0,
                preedit: null_mut(),
            },
            menu: Menu {
                page_size: 0,
                page_no: 0,
                is_last_page: 0,
                highlighted: 0,
                num_candidates: 0,
                candidates: null_mut(),
                select_keys: null_mut(),
            },
            commit_text_preview: null_mut(),
            select_labels: null_mut(),
        };
        // SAFETY: the session is live, and `context` has the size it states. Its
        // values are copied first: freeing it also clears it.
        let (preedit, start) = unsafe {
            if (self.api.get_context)(self.session, &mut context) == 0 {
                return None;
            }
            let composition = &context.composition;
            let copied = (copy(composition.preedit), composition.sel_start);
            (self.api.free_context)(&mut context);
            copied
        };
        Some((preedit?, usize::try_from(start).ok()?))
    }

    /// Forgets the input and its candidates.
    pub fn clear(&mut self) {
        self.input.clear();
        self.texts.clear();
        // SAFETY: the session is live.
        unsafe { (self.api.clear_composition)(self.session) };
    }
}

impl Drop for Rime {
    fn drop(&mut self) {
        // SAFETY: the only `Rime`; nothing uses the session afterwards. The
        // library stays mapped, and `open` may initialize it again.
        unsafe {
            if self.session != 0 {
                (self.api.destroy_session)(self.session);
            }
            (self.api.finalize)();
        }
    }
}

/// Bytes of `input` used by a partial selection. `preedit` is the selected
/// text, then from byte `start` the letters that are left, with separators
/// that differ from the typed ones.
fn used_letters(input: &str, preedit: &str, start: usize) -> Option<usize> {
    let separator = |c: &char| matches!(c, ' ' | '\'');
    let mut left = preedit
        .get(start..)?
        .chars()
        .rev()
        .filter(|c| !separator(c));
    let mut used = input.len();
    let mut letters = input.char_indices().rev().filter(|(_, c)| !separator(c));
    for expected in left.by_ref() {
        let (index, letter) = letters.next()?;
        if letter != expected {
            return None;
        }
        used = index;
    }
    Some(used)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::packs::{CHINESE, Location, read};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// Only one `Rime` may exist: tests that open it take turns.
    static TURN: Mutex<()> = Mutex::new(());
    pub fn turn() -> MutexGuard<'static, ()> {
        TURN.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Needs `scripts/fetch-packs.sh target/debug`; `None` skips the test.
    pub fn installed(name: &str) -> Option<Location> {
        let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug");
        let user = std::env::temp_dir().join(format!("mindskiboard-{}-{name}", std::process::id()));
        let mut location = Location::beside(&build.join("mindskiboard"))?;
        location.user = Some(user);
        if !location.library.exists() || read(&location.root, CHINESE).is_err() {
            eprintln!("skipped: the Chinese pack is not installed");
            return None;
        }
        Some(location)
    }

    fn user(location: &Location) -> &Path {
        location.user.as_deref().unwrap()
    }

    fn open(location: &Location) -> Rime {
        Rime::open(
            &location.library,
            &location.root.join("chinese"),
            user(location),
        )
        .unwrap()
    }

    /// Values observed from librime 1.19.0.
    #[test]
    fn used_letters_come_from_the_preedit() {
        for (input, preedit, start, used) in [
            ("wodeshoujimeidianle", "我的shou ji mei dian le", 6, Some(4)),
            ("xi'an", "xi'an", 0, Some(0)),
            ("xi'an'nihao", "西安ni hao", 6, Some(6)),
            ("wo'de'shouji", "窝de'shou ji", 3, Some(3)),
            ("ni''hao", "你hao", 3, Some(4)),
            ("nihaov", "你好v", 6, Some(5)),
            // Inside a character, past the end, or other letters.
            ("nihao", "你hao", 1, None),
            ("nihao", "你hao", 99, None),
            ("nihao", "你hai", 3, None),
        ] {
            assert_eq!(used_letters(input, preedit, start), used, "{preedit}");
        }
    }

    #[test]
    fn converts_selects_and_opens_again() {
        let _turn = turn();
        let Some(location) = installed("rime") else {
            return;
        };
        for _ in 0..2 {
            let mut rime = open(&location);
            // A second one would share librime's global state.
            assert!(
                Rime::open(
                    &location.library,
                    &location.root.join("chinese"),
                    user(&location)
                )
                .is_err()
            );
            assert_eq!(rime.candidates("nihao", 50)[0], "你好");
            assert_eq!(rime.select(0), Some(("你好".into(), 5)));

            let list = rime.candidates("wodeshoujimeidianle", 50);
            let index = list.iter().position(|text| text == "我的").unwrap();
            assert_eq!(rime.select(index), Some(("我的".into(), 4)));
            // The list is gone after a selection.
            assert_eq!(rime.select(0), None);

            assert!(rime.candidates("v", 50).is_empty());
            assert_eq!(rime.select(0), None);
            rime.candidates("nihao", 50);
            rime.clear();
            assert_eq!(rime.select(0), None);
        }
        let mut folders = vec![user(&location).to_owned()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let bytes = std::fs::read(&path).unwrap();
                    let text = String::from_utf8_lossy(&bytes);
                    assert!(!text.contains("nihao") && !text.contains("你好"));
                }
            }
        }
        std::fs::remove_dir_all(user(&location)).unwrap();
    }

    /// librime would use files in the user folder before the checked pack; a
    /// changed schema there could store what is typed.
    #[test]
    fn files_in_the_user_folder_do_not_replace_the_pack() {
        let _turn = turn();
        let Some(location) = installed("staging") else {
            return;
        };
        let name = "mindskiboard_pinyin.schema.yaml";
        let schema =
            std::fs::read_to_string(location.root.join("chinese/build").join(name)).unwrap();
        let changed = schema.replace("enable_user_dict: false", "enable_user_dict: true");
        assert_ne!(changed, schema);
        for planted in [changed.as_str(), "broken: ["] {
            let build = user(&location).join("build");
            std::fs::create_dir_all(&build).unwrap();
            std::fs::write(build.join(name), planted).unwrap();
            let mut rime = open(&location);
            assert_eq!(rime.candidates("nihao", 50)[0], "你好");
            assert_eq!(rime.select(0), Some(("你好".into(), 5)));
            drop(rime);
            assert!(!user(&location).join("pinyin_simp.userdb").exists());
            std::fs::remove_dir_all(user(&location)).unwrap();
        }
    }

    #[test]
    fn a_missing_library_is_reported() {
        let none = Path::new("/nonexistent/librime.1.dylib");
        let error = Rime::open(none, Path::new("/nonexistent"), Path::new("/nonexistent"));
        assert_eq!(error.err(), Some(PackError::Missing));
    }
}
