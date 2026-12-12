//! Dynamic FFI wrapper around Windows OS built-in `winsqlite3.dll` (SQLite 3 + WAL + FTS5).
//! Zero static C bloat, works identically on GNU MinGW and MSVC toolchains on Windows 10/11.

use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;
use std::sync::OnceLock;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_core::{PCSTR, PCWSTR};

pub const SQLITE_OK: c_int = 0;
pub const SQLITE_ROW: c_int = 100;
pub const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
const SQLITE_OPEN_CREATE: c_int = 0x0000_0004;
const SQLITE_OPEN_FULLMUTEX: c_int = 0x0001_0000;
// SQLITE_TRANSIENT tells SQLite to make its own private copy of bound text immediately.
const SQLITE_TRANSIENT: isize = -1;

type Sqlite3Db = c_void;
type Sqlite3Stmt = c_void;

type FnOpenV2 = unsafe extern "C" fn(
    filename: *const c_char,
    pp_db: *mut *mut Sqlite3Db,
    flags: c_int,
    z_vfs: *const c_char,
) -> c_int;
type FnCloseV2 = unsafe extern "C" fn(db: *mut Sqlite3Db) -> c_int;
type FnExec = unsafe extern "C" fn(
    db: *mut Sqlite3Db,
    sql: *const c_char,
    cb: *const c_void,
    arg: *mut c_void,
    errmsg: *mut *mut c_char,
) -> c_int;
type FnFree = unsafe extern "C" fn(ptr: *mut c_void);
type FnPrepareV2 = unsafe extern "C" fn(
    db: *mut Sqlite3Db,
    sql: *const c_char,
    n_byte: c_int,
    pp_stmt: *mut *mut Sqlite3Stmt,
    pz_tail: *mut *const c_char,
) -> c_int;
type FnStep = unsafe extern "C" fn(stmt: *mut Sqlite3Stmt) -> c_int;
type FnFinalize = unsafe extern "C" fn(stmt: *mut Sqlite3Stmt) -> c_int;
type FnReset = unsafe extern "C" fn(stmt: *mut Sqlite3Stmt) -> c_int;
type FnClearBindings = unsafe extern "C" fn(stmt: *mut Sqlite3Stmt) -> c_int;
type FnBindText = unsafe extern "C" fn(
    stmt: *mut Sqlite3Stmt,
    idx: c_int,
    val: *const c_char,
    n: c_int,
    destructor: isize,
) -> c_int;
type FnBindInt64 = unsafe extern "C" fn(stmt: *mut Sqlite3Stmt, idx: c_int, val: i64) -> c_int;
type FnColumnText = unsafe extern "C" fn(stmt: *mut Sqlite3Stmt, col: c_int) -> *const u8;
type FnColumnBytes = unsafe extern "C" fn(stmt: *mut Sqlite3Stmt, col: c_int) -> c_int;
type FnColumnInt64 = unsafe extern "C" fn(stmt: *mut Sqlite3Stmt, col: c_int) -> i64;
type FnErrmsg = unsafe extern "C" fn(db: *mut Sqlite3Db) -> *const c_char;
type FnBusyTimeout = unsafe extern "C" fn(db: *mut Sqlite3Db, ms: c_int) -> c_int;
type FnCompileOptionUsed = unsafe extern "C" fn(opt: *const c_char) -> c_int;

struct SqliteApi {
    _module: HMODULE,
    open_v2: FnOpenV2,
    close_v2: FnCloseV2,
    exec: FnExec,
    free: FnFree,
    prepare_v2: FnPrepareV2,
    step: FnStep,
    finalize: FnFinalize,
    reset: FnReset,
    clear_bindings: FnClearBindings,
    bind_text: FnBindText,
    bind_int64: FnBindInt64,
    column_text: FnColumnText,
    column_bytes: FnColumnBytes,
    column_int64: FnColumnInt64,
    errmsg: FnErrmsg,
    busy_timeout: FnBusyTimeout,
    compileoption_used: FnCompileOptionUsed,
}

unsafe impl Send for SqliteApi {}
unsafe impl Sync for SqliteApi {}

static SQLITE_API: OnceLock<Option<SqliteApi>> = OnceLock::new();

unsafe fn load_sym<T>(module: HMODULE, name: &[u8]) -> Option<T> {
    let proc = unsafe { GetProcAddress(module, PCSTR(name.as_ptr()))? };
    Some(unsafe { std::mem::transmute_copy(&proc) })
}

fn api() -> Option<&'static SqliteApi> {
    SQLITE_API
        .get_or_init(|| unsafe {
            let wide: Vec<u16> = OsStr::new("winsqlite3.dll")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let module = LoadLibraryW(PCWSTR(wide.as_ptr())).ok()?;
            Some(SqliteApi {
                _module: module,
                open_v2: load_sym(module, b"sqlite3_open_v2\0")?,
                close_v2: load_sym(module, b"sqlite3_close_v2\0")?,
                exec: load_sym(module, b"sqlite3_exec\0")?,
                free: load_sym(module, b"sqlite3_free\0")?,
                prepare_v2: load_sym(module, b"sqlite3_prepare_v2\0")?,
                step: load_sym(module, b"sqlite3_step\0")?,
                finalize: load_sym(module, b"sqlite3_finalize\0")?,
                reset: load_sym(module, b"sqlite3_reset\0")?,
                clear_bindings: load_sym(module, b"sqlite3_clear_bindings\0")?,
                bind_text: load_sym(module, b"sqlite3_bind_text\0")?,
                bind_int64: load_sym(module, b"sqlite3_bind_int64\0")?,
                column_text: load_sym(module, b"sqlite3_column_text\0")?,
                column_bytes: load_sym(module, b"sqlite3_column_bytes\0")?,
                column_int64: load_sym(module, b"sqlite3_column_int64\0")?,
                errmsg: load_sym(module, b"sqlite3_errmsg\0")?,
                busy_timeout: load_sym(module, b"sqlite3_busy_timeout\0")?,
                compileoption_used: load_sym(module, b"sqlite3_compileoption_used\0")?,
            })
        })
        .as_ref()
}

#[cfg(test)]
pub fn is_available() -> bool {
    api().is_some()
}

pub fn has_fts5() -> bool {
    let Some(a) = api() else {
        return false;
    };
    let opt = CString::new("ENABLE_FTS5").unwrap();
    unsafe { (a.compileoption_used)(opt.as_ptr()) != 0 }
}

pub struct Connection {
    api: &'static SqliteApi,
    db: *mut Sqlite3Db,
}

impl Connection {
    pub fn open(path: &Path) -> Result<Self, String> {
        let a = api().ok_or_else(|| "winsqlite3.dll tidak tersedia".to_string())?;
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let path_str = path.to_string_lossy();
        let cpath = CString::new(path_str.as_ref()).map_err(|e| e.to_string())?;
        let mut db: *mut Sqlite3Db = ptr::null_mut();
        let flags = SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_FULLMUTEX;
        let rc = unsafe { (a.open_v2)(cpath.as_ptr(), &mut db, flags, ptr::null()) };
        if rc != SQLITE_OK || db.is_null() {
            if !db.is_null() {
                unsafe {
                    (a.close_v2)(db);
                }
            }
            return Err(format!("sqlite3_open_v2 gagal (rc={rc})"));
        }
        unsafe {
            (a.busy_timeout)(db, 2500);
        }
        let conn = Self { api: a, db };
        let _ = conn.exec("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA temp_store = MEMORY;");
        Ok(conn)
    }

    pub fn last_error(&self) -> String {
        unsafe {
            let ptr = (self.api.errmsg)(self.db);
            if ptr.is_null() {
                "sqlite error".into()
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        }
    }

    pub fn exec(&self, sql: &str) -> Result<(), String> {
        let csql = CString::new(sql).map_err(|e| e.to_string())?;
        let mut errmsg: *mut c_char = ptr::null_mut();
        let rc = unsafe {
            (self.api.exec)(self.db, csql.as_ptr(), ptr::null(), ptr::null_mut(), &mut errmsg)
        };
        if rc != SQLITE_OK {
            let msg = if !errmsg.is_null() {
                let s = unsafe { CStr::from_ptr(errmsg).to_string_lossy().into_owned() };
                unsafe {
                    (self.api.free)(errmsg.cast());
                }
                s
            } else {
                self.last_error()
            };
            return Err(msg);
        }
        Ok(())
    }

    pub fn prepare(&self, sql: &str) -> Result<Statement<'_>, String> {
        let mut stmt: *mut Sqlite3Stmt = ptr::null_mut();
        let bytes = sql.as_bytes();
        let rc = unsafe {
            (self.api.prepare_v2)(
                self.db,
                bytes.as_ptr().cast::<c_char>(),
                bytes.len() as c_int,
                &mut stmt,
                ptr::null_mut(),
            )
        };
        if rc != SQLITE_OK || stmt.is_null() {
            return Err(self.last_error());
        }
        Ok(Statement { conn: self, stmt })
    }

    pub fn transaction<T>(&self, f: impl FnOnce(&Self) -> Result<T, String>) -> Result<T, String> {
        self.exec("BEGIN IMMEDIATE;")?;
        match f(self) {
            Ok(val) => {
                self.exec("COMMIT;")?;
                Ok(val)
            }
            Err(err) => {
                let _ = self.exec("ROLLBACK;");
                Err(err)
            }
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if !self.db.is_null() {
            unsafe {
                (self.api.close_v2)(self.db);
            }
            self.db = ptr::null_mut();
        }
    }
}

pub struct Statement<'a> {
    conn: &'a Connection,
    stmt: *mut Sqlite3Stmt,
}

impl<'a> Statement<'a> {
    pub fn reset(&mut self) {
        unsafe {
            (self.conn.api.reset)(self.stmt);
            (self.conn.api.clear_bindings)(self.stmt);
        }
    }

    pub fn bind_text(&mut self, index: i32, value: &str) -> Result<(), String> {
        let bytes = value.as_bytes();
        let rc = unsafe {
            (self.conn.api.bind_text)(
                self.stmt,
                index,
                bytes.as_ptr().cast::<c_char>(),
                bytes.len() as c_int,
                SQLITE_TRANSIENT,
            )
        };
        if rc != SQLITE_OK {
            return Err(self.conn.last_error());
        }
        Ok(())
    }

    pub fn bind_i64(&mut self, index: i32, value: i64) -> Result<(), String> {
        let rc = unsafe { (self.conn.api.bind_int64)(self.stmt, index, value) };
        if rc != SQLITE_OK {
            return Err(self.conn.last_error());
        }
        Ok(())
    }

    pub fn step(&mut self) -> Result<c_int, String> {
        let rc = unsafe { (self.conn.api.step)(self.stmt) };
        if rc == SQLITE_ROW || rc == SQLITE_DONE {
            Ok(rc)
        } else {
            Err(self.conn.last_error())
        }
    }

    pub fn col_text(&self, col: i32) -> String {
        unsafe {
            let ptr = (self.conn.api.column_text)(self.stmt, col);
            if ptr.is_null() {
                return String::new();
            }
            let len = (self.conn.api.column_bytes)(self.stmt, col).max(0) as usize;
            let slice = std::slice::from_raw_parts(ptr, len);
            String::from_utf8_lossy(slice).into_owned()
        }
    }

    pub fn col_i64(&self, col: i32) -> i64 {
        unsafe { (self.conn.api.column_int64)(self.stmt, col) }
    }
}

impl Drop for Statement<'_> {
    fn drop(&mut self) {
        if !self.stmt.is_null() {
            unsafe {
                (self.conn.api.finalize)(self.stmt);
            }
            self.stmt = ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_winsqlite3_with_wal_and_fts5_search() {
        assert!(is_available(), "winsqlite3.dll must be available on Windows 10/11");
        assert!(has_fts5(), "winsqlite3.dll must support FTS5");

        let dir = std::env::temp_dir().join("wad_test_sqlite_fts5_v1");
        let _ = std::fs::remove_dir_all(&dir);
        let db_path = dir.join("test.db");

        let conn = Connection::open(&db_path).expect("open sqlite db");
        conn.exec(
            "CREATE VIRTUAL TABLE docs USING fts5(id UNINDEXED, body, tokenize='unicode61');",
        )
        .expect("create fts5 table");

        conn.transaction(|tx| {
            let mut ins = tx.prepare("INSERT INTO docs(id, body) VALUES (?1, ?2);")?;
            ins.bind_text(1, "r1")?;
            ins.bind_text(2, "Revisi laporan keuangan kuartal keempat sudah selesai")?;
            assert_eq!(ins.step()?, SQLITE_DONE);

            ins.reset();
            ins.bind_text(1, "r2")?;
            ins.bind_text(2, "Jadwal praktikum algoritma minggu depan")?;
            assert_eq!(ins.step()?, SQLITE_DONE);
            Ok(())
        })
        .expect("tx insert");

        let mut q = conn
            .prepare("SELECT id, body FROM docs WHERE docs MATCH ?1;")
            .expect("prepare match");
        q.bind_text(1, "\"keuangan\"*").unwrap();
        assert_eq!(q.step().unwrap(), SQLITE_ROW);
        assert_eq!(q.col_text(0), "r1");
        assert!(q.col_text(1).contains("kuartal"));
        assert_eq!(q.step().unwrap(), SQLITE_DONE);

        drop(q);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
