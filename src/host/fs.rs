//! `host:fs`: the file operations node:fs and node:fs/promises are made of (`src/js/node/fs.ts`,
//! `src/js/node/fs/promises.ts`). Each is small and typed; node's signatures (encodings, options
//! objects, flags) are the modules', in TypeScript. Each has two forms: one that runs at once
//! (`readText`), and one that runs on the loop's pool of threads and then calls its callback with
//! `(error, value)` on the engine's thread (`readTextAsync`).
//!
//! An operation that fails throws, or calls back with, a message of three words, `<code> <errno>
//! <syscall>` (`ENOENT -4058 open`): node's code and number of the system's error, and the call
//! node names in its message for that operation. The modules make node's error of it. The codes
//! and the numbers are libuv's as node reports them on this system: on Windows libuv's own
//! numbers (`ENOENT` is -4058) and its reading of the Windows error (an access denied is `EPERM`),
//! elsewhere the negated `errno`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use tsundere_vm::{CallError, Callback, Context, Exception, IntoJs, List, Throw};

use super::{Env, Sink};

/// A failed operation as the modules read it.
#[derive(Clone, Copy, Debug)]
pub struct SysError {
    code: &'static str,
    syscall: &'static str,
}

impl SysError {
    fn new(code: &'static str, syscall: &'static str) -> SysError {
        SysError { code, syscall }
    }

    /// `<code> <errno> <syscall>`.
    pub fn text(self) -> String {
        format!("{} {} {}", self.code, errno(self.code), self.syscall)
    }
}

impl From<SysError> for Throw {
    fn from(e: SysError) -> Throw {
        Throw::error(e.text())
    }
}

/// The codes tsun names, with libuv's number for each on Windows, Linux and macOS.
const CODES: &[(&str, i32, i32, i32)] = &[
    ("EPERM", -4048, -1, -1),
    ("ENOENT", -4058, -2, -2),
    ("EIO", -4070, -5, -5),
    ("EBADF", -4083, -9, -9),
    ("ENOMEM", -4057, -12, -12),
    ("EACCES", -4092, -13, -13),
    ("EBUSY", -4082, -16, -16),
    ("EEXIST", -4075, -17, -17),
    ("EXDEV", -4037, -18, -18),
    ("ENOTDIR", -4052, -20, -20),
    ("EISDIR", -4068, -21, -21),
    ("EINVAL", -4071, -22, -22),
    ("ENFILE", -4061, -23, -23),
    ("EMFILE", -4066, -24, -24),
    ("ETXTBSY", -4038, -26, -26),
    ("EFBIG", -4036, -27, -27),
    ("ENOSPC", -4055, -28, -28),
    ("EROFS", -4043, -30, -30),
    ("EMLINK", -4032, -31, -31),
    ("ENAMETOOLONG", -4064, -36, -63),
    ("ENOTEMPTY", -4051, -39, -66),
    ("ELOOP", -4067, -40, -62),
    ("UNKNOWN", -4094, -4094, -4094),
];

/// node's number of a code on this system.
fn errno(code: &str) -> i32 {
    let row = CODES.iter().find(|r| r.0 == code).unwrap_or(&CODES[CODES.len() - 1]);
    if cfg!(windows) {
        row.1
    } else if cfg!(target_os = "macos") {
        row.3
    } else {
        row.2
    }
}

/// node's code of a system error.
fn code(e: &io::Error) -> &'static str {
    if let Some(raw) = e.raw_os_error() {
        if cfg!(windows) {
            // libuv's `uv_translate_sys_error`, for the errors of file operations.
            return match raw {
                2 | 3 | 15 | 123 | 126 | 161 | 203 | 267 | 4392 => "ENOENT",
                5 | 1314 => "EPERM",
                740 | 998 | 1920 => "EACCES",
                80 | 183 => "EEXIST",
                145 => "ENOTEMPTY",
                32 | 33 | 170 => "EBUSY",
                1 => "EISDIR",
                87 => "EINVAL",
                17 => "EXDEV",
                4 => "EMFILE",
                39 | 112 => "ENOSPC",
                19 => "EROFS",
                206 => "ENAMETOOLONG",
                1921 => "ELOOP",
                6 => "EBADF",
                8 | 14 => "ENOMEM",
                23 | 1117 => "EIO",
                _ => "UNKNOWN",
            };
        }
        let row = CODES.iter().find(|r| (if cfg!(target_os = "macos") { r.3 } else { r.2 }) == -raw);
        return row.map_or("UNKNOWN", |r| r.0);
    }
    match e.kind() {
        io::ErrorKind::NotFound => "ENOENT",
        io::ErrorKind::PermissionDenied => "EACCES",
        io::ErrorKind::AlreadyExists => "EEXIST",
        io::ErrorKind::NotADirectory => "ENOTDIR",
        io::ErrorKind::IsADirectory => "EISDIR",
        io::ErrorKind::DirectoryNotEmpty => "ENOTEMPTY",
        io::ErrorKind::InvalidInput => "EINVAL",
        _ => "UNKNOWN",
    }
}

fn sys(e: &io::Error, syscall: &'static str) -> SysError {
    SysError::new(code(e), syscall)
}

fn is_dir(path: &str) -> bool {
    Path::new(path).is_dir()
}

/// A file opened to read; a directory is node's `EISDIR` of the read (Windows refuses to open
/// it, where node's libuv opens it and fails at the read).
fn open_read(path: &str) -> Result<File, SysError> {
    File::open(path).map_err(|e| if is_dir(path) { SysError::new("EISDIR", "read") } else { sys(&e, "open") })
}

pub fn read_bytes(path: &str) -> Result<Vec<u8>, SysError> {
    let mut bytes = Vec::new();
    open_read(path)?.read_to_end(&mut bytes).map_err(|e| sys(&e, "read"))?;
    Ok(bytes)
}

/// The file's text: UTF-8, a byte sequence that is not UTF-8 read as U+FFFD (as node decodes).
pub fn read_text(path: &str) -> Result<String, SysError> {
    let bytes = read_bytes(path)?;
    Ok(String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// The flags of a write: added at the end, and refused when the file exists.
const APPEND: u32 = 1;
const EXCLUSIVE: u32 = 2;

pub fn write(path: &str, bytes: &[u8], flags: u32) -> Result<(), SysError> {
    let mut options = OpenOptions::new();
    if flags & APPEND != 0 {
        options.append(true);
    } else {
        options.write(true).truncate(true);
    }
    if flags & EXCLUSIVE != 0 {
        options.create_new(true);
    } else {
        options.create(true);
    }
    let mut file = options.open(path).map_err(|e| {
        if e.kind() != io::ErrorKind::AlreadyExists && is_dir(path) {
            // As node: on Windows libuv opens a directory to append to it and fails at the write.
            SysError::new("EISDIR", if cfg!(windows) && flags & APPEND != 0 { "write" } else { "open" })
        } else {
            sys(&e, "open")
        }
    })?;
    file.write_all(bytes).map_err(|e| sys(&e, "write"))
}

/// Standard input, read to its end.
pub fn read_stdin() -> Result<Vec<u8>, SysError> {
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes).map_err(|e| sys(&e, "read"))?;
    Ok(bytes)
}

/// Writes to standard output (1) or standard error (2).
pub fn write_stdio(fd: u32, bytes: &[u8]) -> Result<(), SysError> {
    let r = match fd {
        1 => io::stdout().lock().write_all(bytes).and_then(|()| io::stdout().flush()),
        2 => io::stderr().lock().write_all(bytes),
        _ => return Err(SysError::new("EBADF", "write")),
    };
    r.map_err(|e| sys(&e, "write"))
}

/// Milliseconds since 1970 as node computes them (`sec * 1e3 + nsec / 1e6`).
fn ms(t: io::Result<SystemTime>) -> f64 {
    match t.map(|t| t.duration_since(UNIX_EPOCH)) {
        Ok(Ok(d)) => d.as_secs() as f64 * 1e3 + d.subsec_nanos() as f64 / 1e6,
        Ok(Err(before)) => -(before.duration().as_secs() as f64 * 1e3 + before.duration().subsec_nanos() as f64 / 1e6),
        Err(_) => 0.0,
    }
}

/// What a stat gives the modules: the kind (1 a file, 2 a directory, 3 a symbolic link, 0 any
/// other), the size, the mode, and the times of the last change of the contents, the last
/// access, the last change of the file and its making, in milliseconds since 1970.
pub type Stat = [f64; 7];

pub fn stat(path: &str, follow: bool) -> Result<Stat, SysError> {
    let m = if follow { fs::metadata(path) } else { fs::symlink_metadata(path) }.map_err(|e| sys(&e, if follow { "stat" } else { "lstat" }))?;
    let t = m.file_type();
    let kind = if t.is_symlink() {
        3.0
    } else if t.is_dir() {
        2.0
    } else if t.is_file() {
        1.0
    } else {
        0.0
    };
    #[cfg(unix)]
    let (mode, changed) = {
        use std::os::unix::fs::MetadataExt;
        (m.mode() as f64, m.ctime() as f64 * 1e3 + m.ctime_nsec() as f64 / 1e6)
    };
    // As libuv makes them: the kind's bits and read (and write unless the file is read-only)
    // for everyone; Windows' change time is not in std, the last write stands for it.
    #[cfg(not(unix))]
    let (mode, changed) = {
        let kind_bits = if t.is_symlink() {
            0o120000
        } else if t.is_dir() {
            0o040000
        } else {
            0o100000
        };
        ((kind_bits | if m.permissions().readonly() { 0o444 } else { 0o666 }) as f64, ms(m.modified()))
    };
    let size = if t.is_dir() && cfg!(windows) { 0.0 } else { m.len() as f64 };
    Ok([kind, size, mode, ms(m.modified()), ms(m.accessed()), changed, ms(m.created())])
}

/// The names in a directory, in node's order: on Windows the order the system lists them, on
/// every other system sorted by their bytes (libuv sorts what `scandir` gives with `strcmp`,
/// where the system's own order is the file system's: a hash's on ext4).
pub fn read_dir(path: &str) -> Result<List<String>, SysError> {
    let entries = fs::read_dir(path).map_err(|e| if Path::new(path).exists() && !is_dir(path) { SysError::new("ENOTDIR", "scandir") } else { sys(&e, "scandir") })?;
    let mut found = Vec::new();
    for entry in entries {
        found.push(entry.map_err(|e| sys(&e, "scandir"))?.file_name().to_string_lossy().into_owned());
    }
    if !cfg!(windows) {
        found.sort_unstable_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    }
    let mut names = List::default();
    for name in found {
        names.push(name);
    }
    Ok(names)
}

/// Makes the directory; with `recursive`, the ones above it that are missing too, and gives the
/// first one made (as the path was written), or none when it was there.
pub fn make_dir(path: &str, recursive: bool) -> Result<Option<String>, SysError> {
    if !recursive {
        return fs::create_dir(path).map(|()| None).map_err(|e| sys(&e, "mkdir"));
    }
    let p = Path::new(path);
    let mut first = None;
    for a in p.ancestors().filter(|a| !a.as_os_str().is_empty()) {
        match fs::metadata(a) {
            Ok(m) if m.is_dir() => break,
            Ok(_) => return Err(SysError::new(if a == p { "EEXIST" } else { "ENOTDIR" }, "mkdir")),
            Err(_) => first = Some(a),
        }
    }
    fs::create_dir_all(p).map_err(|e| sys(&e, "mkdir"))?;
    Ok(first.map(|a| a.to_string_lossy().into_owned()))
}

/// Removes a file, or a directory (with what is in it when `recursive`).
pub fn remove(path: &str, recursive: bool) -> Result<(), SysError> {
    let m = fs::symlink_metadata(path).map_err(|e| sys(&e, "rm"))?;
    let r = if m.is_dir() {
        if recursive { fs::remove_dir_all(path) } else { fs::remove_dir(path) }
    } else if cfg!(windows) && m.file_type().is_symlink() && is_dir(path) {
        // A link to a directory is one on Windows.
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    };
    r.map_err(|e| sys(&e, "rm"))
}

pub fn unlink(path: &str) -> Result<(), SysError> {
    fs::remove_file(path).map_err(|e| sys(&e, "unlink"))
}

pub fn rename(from: &str, to: &str) -> Result<(), SysError> {
    fs::rename(from, to).map_err(|e| sys(&e, "rename"))
}

/// Copies a file; with `exclusive`, refused when the copy exists.
pub fn copy_file(from: &str, to: &str, exclusive: bool) -> Result<(), SysError> {
    if exclusive && Path::new(to).exists() {
        return Err(SysError::new("EEXIST", "copyfile"));
    }
    if !cfg!(windows) && is_dir(from) {
        return Err(SysError::new("EISDIR", "copyfile"));
    }
    fs::copy(from, to).map(drop).map_err(|e| sys(&e, "copyfile"))
}

/// The callback of an operation run on the pool: `(error, value)`, one of the two null.
type Done<T> = Callback<(Option<String>, Option<T>)>;

/// Calls the callback with the operation's result.
fn answer<'e, T: IntoJs<'e>>(ctx: &Context<'e>, done: &Done<T>, result: Result<T, SysError>) -> Result<(), Exception<'e>> {
    let args = match result {
        Ok(v) => (None, Some(v)),
        Err(e) => (Some(e.text()), None),
    };
    match done.call(ctx, args) {
        Ok(()) | Err(CallError::ContextGone) => Ok(()),
        Err(CallError::Threw(e)) => Err(e),
    }
}

pub fn define<S: Sink>(s: &mut S, env: &Rc<Env>) {
    s.function("readBytes", |path: &str| -> Result<Vec<u8>, Throw> { Ok(read_bytes(path)?) });
    s.function("readText", |path: &str| -> Result<String, Throw> { Ok(read_text(path)?) });
    s.function("readStdin", || -> Result<Vec<u8>, Throw> { Ok(read_stdin()?) });
    s.function("writeBytes", |path: &str, bytes: &[u8], flags: u32| -> Result<(), Throw> { Ok(write(path, bytes, flags)?) });
    s.function("writeText", |path: &str, text: &str, flags: u32| -> Result<(), Throw> { Ok(write(path, text.as_bytes(), flags)?) });
    s.function("writeStdio", |fd: u32, bytes: &[u8]| -> Result<(), Throw> { Ok(write_stdio(fd, bytes)?) });
    s.function("exists", |path: &str| Path::new(path).exists());
    s.function("stat", |path: &str, follow: bool| -> Result<Stat, Throw> { Ok(stat(path, follow)?) });
    s.function("readDir", |path: &str| -> Result<List<String>, Throw> { Ok(read_dir(path)?) });
    s.function("makeDir", |path: &str, recursive: bool| -> Result<Option<String>, Throw> { Ok(make_dir(path, recursive)?) });
    s.function("remove", |path: &str, recursive: bool| -> Result<(), Throw> { Ok(remove(path, recursive)?) });
    s.function("unlink", |path: &str| -> Result<(), Throw> { Ok(unlink(path)?) });
    s.function("rename", |from: &str, to: &str| -> Result<(), Throw> { Ok(rename(from, to)?) });
    s.function("copyFile", |from: &str, to: &str, exclusive: bool| -> Result<(), Throw> { Ok(copy_file(from, to, exclusive)?) });

    // The same on the pool of threads. Each argument is the operation's own copy (`String`,
    // `Vec<u8>`): the worker reads no value of the engine's.
    let lp = env.event_loop.clone();
    s.function("readBytesAsync", move |path: String, done: Done<Vec<u8>>| lp.spawn(move || read_bytes(&path), move |ctx, r| answer(ctx, &done, r)));
    let lp = env.event_loop.clone();
    s.function("readTextAsync", move |path: String, done: Done<String>| lp.spawn(move || read_text(&path), move |ctx, r| answer(ctx, &done, r)));
    let lp = env.event_loop.clone();
    s.function("writeBytesAsync", move |path: String, bytes: Vec<u8>, flags: u32, done: Done<()>| {
        lp.spawn(move || write(&path, &bytes, flags), move |ctx, r| answer(ctx, &done, r))
    });
    let lp = env.event_loop.clone();
    s.function("writeTextAsync", move |path: String, text: String, flags: u32, done: Done<()>| {
        lp.spawn(move || write(&path, text.as_bytes(), flags), move |ctx, r| answer(ctx, &done, r))
    });
    let lp = env.event_loop.clone();
    s.function("statAsync", move |path: String, follow: bool, done: Done<Stat>| lp.spawn(move || stat(&path, follow), move |ctx, r| answer(ctx, &done, r)));
    let lp = env.event_loop.clone();
    s.function("readDirAsync", move |path: String, done: Done<List<String>>| lp.spawn(move || read_dir(&path), move |ctx, r| answer(ctx, &done, r)));
    let lp = env.event_loop.clone();
    s.function("makeDirAsync", move |path: String, recursive: bool, done: Done<Option<String>>| {
        lp.spawn(move || make_dir(&path, recursive), move |ctx, r| answer(ctx, &done, r))
    });
    let lp = env.event_loop.clone();
    s.function("removeAsync", move |path: String, recursive: bool, done: Done<()>| lp.spawn(move || remove(&path, recursive), move |ctx, r| answer(ctx, &done, r)));
    let lp = env.event_loop.clone();
    s.function("unlinkAsync", move |path: String, done: Done<()>| lp.spawn(move || unlink(&path), move |ctx, r| answer(ctx, &done, r)));
    let lp = env.event_loop.clone();
    s.function("renameAsync", move |from: String, to: String, done: Done<()>| lp.spawn(move || rename(&from, &to), move |ctx, r| answer(ctx, &done, r)));
    let lp = env.event_loop.clone();
    s.function("copyFileAsync", move |from: String, to: String, exclusive: bool, done: Done<()>| {
        lp.spawn(move || copy_file(&from, &to, exclusive), move |ctx, r| answer(ctx, &done, r))
    });
}
