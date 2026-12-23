//! Simplified Chinese: librime with the schema in `rime/`, loaded at run time.
//! Only the `RimeApi` entries used here are typed; the rest are skipped.

use ime_bench::{PAGE, print_memory, run};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::mem::{size_of, transmute};
use std::path::Path;
use std::ptr::null;
use std::time::Instant;

/// Positions in `RimeApi` after `data_size` (rime_api.h, librime 1.19.0).
mod slot {
    pub const SETUP: usize = 0;
    pub const INITIALIZE: usize = 2;
    pub const FINALIZE: usize = 3;
    pub const START_MAINTENANCE: usize = 4;
    pub const JOIN_MAINTENANCE: usize = 6;
    pub const CREATE_SESSION: usize = 13;
    pub const DESTROY_SESSION: usize = 15;
    pub const CLEAR_COMPOSITION: usize = 20;
    pub const SELECT_SCHEMA: usize = 34;
    pub const GET_VERSION: usize = 72;
    pub const LIST_BEGIN: usize = 75;
    pub const LIST_NEXT: usize = 76;
    pub const LIST_END: usize = 77;
    pub const SET_INPUT: usize = 89;
    pub const COUNT: usize = 101;
}

#[repr(C)]
struct Api {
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
    text: *const c_char,
    comment: *const c_char,
    reserved: *mut c_void,
}

type Session = usize;
type ListFn = unsafe extern "C" fn(*mut CandidateIterator) -> c_int;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/rime");
    let library_name = if cfg!(windows) {
        "dist/lib/rime.dll"
    } else {
        "dist/lib/librime.1.dylib"
    };
    let path = |name: &str| {
        CString::new(root.join(name).to_str().expect("UTF-8 path")).expect("no NUL in path")
    };
    std::fs::create_dir_all(root.join("user")).expect("user directory");
    let (shared, user) = (path("shared"), path("user"));
    let traits = Traits {
        data_size: (size_of::<Traits>() - size_of::<c_int>()) as c_int,
        shared_data_dir: shared.as_ptr(),
        user_data_dir: user.as_ptr(),
        distribution_name: c"ime-bench".as_ptr(),
        distribution_code_name: c"ime-bench".as_ptr(),
        distribution_version: c"1".as_ptr(),
        app_name: c"rime.ime-bench".as_ptr(),
        modules: null(),
        min_log_level: 2,
        log_dir: c"".as_ptr(),
        prebuilt_data_dir: null(),
        staging_dir: null(),
    };

    print_memory("before load");
    let start = Instant::now();
    // SAFETY: the file is the pinned official build; every signature and slot
    // below matches its rime_api.h, and pointers passed outlive the calls.
    unsafe {
        let library = libloading::Library::new(root.join(library_name))
            .unwrap_or_else(|e| panic!("{e}; run fetch-data.sh"));
        let get_api: libloading::Symbol<unsafe extern "C" fn() -> *const Api> =
            library.get(b"rime_get_api\0").expect("rime_get_api");
        let api = &*get_api();
        // Older builds have fewer entries: refuse them before reading any.
        let needed = size_of::<Api>() - size_of::<c_int>();
        assert!(
            api.data_size as usize >= needed,
            "librime is older than 1.19.0"
        );
        let entry = |index: usize| {
            assert!(!api.entries[index].is_null(), "entry {index} is missing");
            api.entries[index]
        };
        let setup: unsafe extern "C" fn(*const Traits) = transmute(entry(slot::SETUP));
        let initialize: unsafe extern "C" fn(*const Traits) = transmute(entry(slot::INITIALIZE));
        let finalize: unsafe extern "C" fn() = transmute(entry(slot::FINALIZE));
        let maintain: unsafe extern "C" fn(c_int) -> c_int =
            transmute(entry(slot::START_MAINTENANCE));
        let join: unsafe extern "C" fn() = transmute(entry(slot::JOIN_MAINTENANCE));
        let create: unsafe extern "C" fn() -> Session = transmute(entry(slot::CREATE_SESSION));
        let destroy: unsafe extern "C" fn(Session) -> c_int =
            transmute(entry(slot::DESTROY_SESSION));
        let clear: unsafe extern "C" fn(Session) = transmute(entry(slot::CLEAR_COMPOSITION));
        let select: unsafe extern "C" fn(Session, *const c_char) -> c_int =
            transmute(entry(slot::SELECT_SCHEMA));
        let version: unsafe extern "C" fn() -> *const c_char = transmute(entry(slot::GET_VERSION));
        let begin: unsafe extern "C" fn(Session, *mut CandidateIterator) -> c_int =
            transmute(entry(slot::LIST_BEGIN));
        let next: ListFn = transmute(entry(slot::LIST_NEXT));
        let end: unsafe extern "C" fn(*mut CandidateIterator) = transmute(entry(slot::LIST_END));
        let set_input: unsafe extern "C" fn(Session, *const c_char) -> c_int =
            transmute(entry(slot::SET_INPUT));

        setup(&traits);
        initialize(&traits);
        println!("librime {}", CStr::from_ptr(version()).to_string_lossy());
        // Compiles the dictionary on the first run only.
        if maintain(1) != 0 {
            join();
        }
        let session = create();
        assert_ne!(session, 0, "session");
        assert_ne!(select(session, c"bench_pinyin".as_ptr()), 0, "schema");

        let convert = |pinyin: &str| {
            let input = CString::new(pinyin).expect("no NUL in input");
            clear(session);
            set_input(session, input.as_ptr());
            let mut list = CandidateIterator {
                ptr: std::ptr::null_mut(),
                index: 0,
                text: null(),
                comment: null(),
                reserved: std::ptr::null_mut(),
            };
            let mut candidates = Vec::new();
            if begin(session, &mut list) != 0 {
                while candidates.len() < PAGE && next(&mut list) != 0 {
                    candidates.push(CStr::from_ptr(list.text).to_string_lossy().into_owned());
                }
                end(&mut list);
            }
            candidates
        };
        assert!(!convert("a").is_empty(), "the dictionary answers");
        println!("load: {:?}", start.elapsed());
        print_memory("after load");
        run(include_str!("../../cases/zh.tsv"), convert);
        print_memory("after cases");
        destroy(session);
        finalize();
    }
}
