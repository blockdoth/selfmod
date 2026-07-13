#![feature(ascii_char)]
#![allow(unused)]

use std::error::Error;
use std::ffi::{CString, c_char, c_int, c_void};
use std::{ptr::*, slice, str::*};

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;

fn to_sqlite_err(code: i32) -> String {
    match code & 0xff {
        0 => "SQLITE_OK: operation completed successfully",
        1 => "SQLITE_ERROR: generic SQL error",
        2 => "SQLITE_INTERNAL: internal SQLite error",
        5 => "SQLITE_BUSY: database is busy",
        9 => "SQLITE_INTERRUPT: operation was interrupted",
        10 => "SQLITE_IOERR: disk I/O error",
        11 => "SQLITE_CORRUPT: database is corrupted",
        12 => "SQLITE_NOTFOUND: unknown operation or object",
        14 => "SQLITE_CANTOPEN: unable to open database file",
        17 => "SQLITE_SCHEMA: database schema changed",
        18 => "SQLITE_TOOBIG: string or blob is too large",
        19 => "SQLITE_CONSTRAINT: constraint violation",
        20 => "SQLITE_MISMATCH: datatype mismatch",
        21 => "SQLITE_MISUSE: SQLite API used incorrectly",
        25 => "SQLITE_RANGE: bind parameter or column index out of range",
        26 => "SQLITE_NOTADB: file is not a valid SQLite database",
        27 => "SQLITE_NOTICE: SQLite notice",
        28 => "SQLITE_WARNING: SQLite warning",
        100 => "SQLITE_ROW: sqlite3_step produced another row",
        101 => "SQLITE_DONE: sqlite3_step finished",
        _ => return format!("unknown SQLite result code {code}"),
    }
    .to_owned()
}

#[repr(C)]
#[allow(non_camel_case_types)]
struct sqlite3_stmt {
    _private: [u8; 0],
}

#[repr(C)]
#[allow(non_camel_case_types)]
struct sqlite3_handle {
    _private: [u8; 0],
}

#[allow(non_camel_case_types)]
type sqlite3_destructor = Option<unsafe extern "C" fn(*mut c_void)>;

#[link(name = "sqlite3")]
unsafe extern "C" {
    fn sqlite3_open(
        filename: *const c_char,         /* Database filename (UTF-8) */
        pp_db: *mut *mut sqlite3_handle, /* OUT: SQLite db handle */
    ) -> c_int;

    fn sqlite3_close(db: *mut sqlite3_handle) -> c_int;
    fn sqlite3_malloc64(size: u64) -> *mut c_void;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_exec(
        arg1: *mut sqlite3_handle, /* An open database */
        sql: *const c_char,        /* SQL to be evaluated */
        callback: Option<
            unsafe extern "C" fn(
                /* Callback function */
                arg1: *mut c_void,
                arg2: c_int,
                arg3: *mut *mut c_char,
                arg4: *mut *mut c_char,
            ) -> c_int,
        >,
        arg2: *mut c_void,        /* 1st argument to callback */
        errmsg: *mut *mut c_char, /* Error msg written here */
    ) -> c_int;

    fn sqlite3_prepare_v2(
        db: *mut sqlite3_handle,                  /* Database handle */
        sql: *const c_char,                       /* SQL statement, UTF-8 encoded */
        max_sql_len: c_int,                       /* Maximum length of zSql in bytes. */
        statement_handle: *mut *mut sqlite3_stmt, /* OUT: Statement handle */
        unused_sql: *mut *const c_char,           /* OUT: Pointer to unused portion of zSql */
    ) -> c_int;
    fn sqlite3_step(statement_handle: *mut sqlite3_stmt) -> c_int;
    fn sqlite3_finalize(statement_handle: *mut sqlite3_stmt) -> c_int;

    fn sqlite3_bind_blob(
        statement_handle: *mut sqlite3_stmt,
        index: c_int,
        value: *const c_void,
        value_len: c_int,
        destructor: sqlite3_destructor,
    ) -> c_int;
    fn sqlite3_bind_text(
        statement_handle: *mut sqlite3_stmt,
        index: c_int,
        value: *const i8,
        value_len: c_int,
        destructor: sqlite3_destructor,
    ) -> c_int;

    fn sqlite3_bind_int64(statement_handle: *mut sqlite3_stmt, index: c_int, value: i64) -> c_int;

    fn sqlite3_column_blob(
        statement_handle: *mut sqlite3_stmt,
        column_index: c_int,
    ) -> *const c_void;
    fn sqlite3_column_int64(statement_handle: *mut sqlite3_stmt, column_index: c_int) -> i64;
    fn sqlite3_column_text(statement_handle: *mut sqlite3_stmt, column_index: c_int) -> *const u8;
    fn sqlite3_column_bytes(statement_handle: *mut sqlite3_stmt, column_index: c_int) -> c_int;

}

struct Statement {
    handle: *mut sqlite3_stmt,
}

impl Statement {
    fn step(&mut self) -> Result<bool, Box<dyn Error>> {
        let status = unsafe { sqlite3_step(self.handle) };

        match status {
            SQLITE_ROW => Ok(true),
            SQLITE_DONE => Ok(false),
            code => Err(format!("sqlite3_step failed with code {code}").into()),
        }
    }
}

impl Drop for Statement {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                sqlite3_finalize(self.handle);
            }
        }
    }
}
struct Connection {
    handle: *mut sqlite3_handle,
}

impl Connection {
    fn open(path: &str) -> Result<Self, Box<dyn Error>> {
        let c_string = CString::from_str(path)?;
        let mut handle: *mut sqlite3_handle = null_mut();

        let status = unsafe { sqlite3_open(c_string.as_ptr(), &mut handle) };

        match status {
            SQLITE_OK => Ok(Self { handle }),
            code => Err(format!("Opening db at {path} failed with code {code}").into()),
        }
    }

    // fn execute_raw(&self, sql: &str) -> Result<(), Box<dyn Error>> {
    //     let sql = CString::new(sql)?;

    //     let status =
    //         unsafe { sqlite3_exec(self.handle, sql.as_ptr(), None, null_mut(), null_mut()) };

    //     match status {
    //         SQLITE_OK => Ok(()),
    //         code => Err(format!("sqlite3_exec failed with code {code}").into()),
    //     }
    // }

    fn prepare(&self, sql: &str) -> Result<Statement, Box<dyn Error>> {
        let sql = CString::new(sql)?;
        let mut statement_handle: *mut sqlite3_stmt = null_mut();

        let status = unsafe {
            sqlite3_prepare_v2(
                self.handle,
                sql.as_ptr(),
                -1,
                &mut statement_handle,
                null_mut(),
            )
        };

        match status {
            SQLITE_OK => Ok(Statement {
                handle: statement_handle,
            }),
            code => Err(format!("sqlite3_prepare_v2 failed with code {code}").into()),
        }
    }

    fn execute(&self, sql: &str) -> Result<(), Box<dyn Error>> {
        let mut statement = self.prepare(sql)?;

        match statement.step()? {
            false => Ok(()),
            true => Err("execute unexpectedly returned a row".into()),
        }
    }

    fn insert(&self, sql: &str, binds: Vec<Bind>) -> Result<(), Box<dyn Error>> {
        let mut statement = self.prepare(sql)?;

        for (i, bind) in binds.iter().enumerate() {
            bind.apply(&statement, i)?;
            println!("Bound {bind:?}");
        }
        println!("Bound all");

        match statement.step()? {
            false => Ok(()),
            true => Err("execute unexpectedly returned a row".into()),
        }
    }

    fn querry(
        &self,
        sql: &str,
        binds: Vec<Bind>,
        return_typ: Vec<ColumnTyp>,
    ) -> Result<SqlResult, Box<dyn Error>> {
        let mut statement = self.prepare(sql)?;

        for (i, bind) in binds.iter().enumerate() {
            bind.apply(&statement, i)?;
            println!("Bound {bind:?}");
        }

        let res_col_count = return_typ.len();
        let mut res = vec![vec![]; res_col_count];

        while statement.step()? {
            for (i, typ) in return_typ.iter().enumerate() {
                let value = typ.get_from_statement(&statement, i)?;

                res.get_mut(i).expect("invariant").push(value);
            }
        }

        Ok(SqlResult { inner: res })
    }
}

#[derive(Debug)]
enum Bind<'a> {
    Text(&'a str),
    Int(i64),
    Blob(&'a [u8]),
}

impl Bind<'_> {
    fn apply(&self, statement: &Statement, index: usize) -> Result<(), Box<dyn Error>> {
        let statement = statement.handle;
        let index = index as c_int + 1; // Stinky sqlite is 1 indexed
        let status = match self {
            Bind::Text(value) => unsafe {
                sqlite3_bind_text(
                    statement,
                    index,
                    value.as_ptr().cast(),
                    value.len().try_into()?,
                    None,
                )
            },

            Bind::Int(value) => unsafe { sqlite3_bind_int64(statement, index, *value) },
            Bind::Blob(value) => unsafe {
                sqlite3_bind_blob(
                    statement,
                    index,
                    value.as_ptr().cast(),
                    value.len().try_into()?,
                    None,
                )
            },
        };

        match status {
            SQLITE_OK => Ok(()),
            code => Err(format!(
                "binding parameter {index} failed with code {} for {self:?}",
                to_sqlite_err(code)
            )
            .into()),
        }
    }
}
struct SqlResult {
    inner: Vec<Vec<ColumnValue>>,
}

impl SqlResult {
    fn get_text_column(&self, idx: usize) -> Result<Vec<&str>, Box<dyn Error>> {
        self.inner[idx]
            .iter()
            .map(|v| match v {
                ColumnValue::Text(s) => Ok(s.as_str()),
                ColumnValue::Null => Err("Null".into()),
                _ => Err("wrong type".into()),
            })
            .collect()
    }

    fn get_int_column(&self, idx: usize) -> Result<Vec<i64>, Box<dyn Error>> {
        self.inner[idx]
            .iter()
            .map(|v| match v {
                ColumnValue::Int(i) => Ok(*i),
                ColumnValue::Null => Err("Null".into()),
                _ => Err("wrong type".into()),
            })
            .collect()
    }

    fn get_blob_column(&self, idx: usize) -> Result<Vec<&[u8]>, Box<dyn Error>> {
        self.inner[idx]
            .iter()
            .map(|v| match v {
                ColumnValue::Blob(b) => Ok(b.as_slice()),
                ColumnValue::Null => Err("Null".into()),
                _ => Err("wrong type".into()),
            })
            .collect()
    }
}

enum ColumnTyp {
    Text,
    Int,
    Blob,
}

#[derive(Debug, Clone)]
enum ColumnValue {
    Text(String),
    Int(i64),
    Blob(Vec<u8>),
    Null,
}

impl ColumnTyp {
    fn get_from_statement(
        &self,
        statement: &Statement,
        column_index: usize,
    ) -> Result<ColumnValue, Box<dyn Error>> {
        let statement = statement.handle;
        let column_index = column_index.try_into()?;
        match self {
            ColumnTyp::Text => {
                let ptr = unsafe { sqlite3_column_text(statement, column_index) };

                if ptr.is_null() {
                    return Ok(ColumnValue::Null);
                }

                let len: usize =
                    unsafe { sqlite3_column_bytes(statement, column_index) }.try_into()?;

                let bytes = unsafe { slice::from_raw_parts(ptr, len) };

                Ok(ColumnValue::Text(str::from_utf8(bytes)?.to_owned()))
            }

            ColumnTyp::Int => Ok(ColumnValue::Int(unsafe {
                sqlite3_column_int64(statement, column_index)
            })),

            ColumnTyp::Blob => {
                let ptr = unsafe { sqlite3_column_blob(statement, column_index) };

                let len: usize =
                    unsafe { sqlite3_column_bytes(statement, column_index) }.try_into()?;

                if len == 0 {
                    return Ok(ColumnValue::Blob(Vec::new()));
                }

                if ptr.is_null() {
                    return Err("null blob pointer".into());
                }

                let bytes = unsafe { slice::from_raw_parts(ptr.cast(), len) };

                Ok(ColumnValue::Blob(bytes.to_vec()))
            }
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                sqlite3_close(self.handle);
            }

            self.handle = null_mut();
        }
    }
}



fn main() -> Result<(), Box<dyn Error>> {
    let conn = Connection::open(":memory:")?;

    conn.execute(
        "
      CREATE TABLE person (
        cock INTEGER NOT NULL,
        ball BLOB NOT NULL,
        piss TEXT NOT NULL
        );
        ",
    )?;
    println!("Created table");

    conn.insert(
        "
      INSERT INTO person (cock, ball, piss)
      VALUES (?, ?, ?);
      ",
        vec![Bind::Int(69), Bind::Blob(b"yes"), Bind::Text("yes")],
    )?;
    println!("Inserted values");

    let res = conn.querry(
        // prepared statements under the hood
        "SELECT cock, ball, piss FROM person WHERE cock >= ? AND piss IS ?",
        vec![
            // sql bindings
            Bind::Int(67),
            Bind::Text("yes"),
        ],
        vec![
            // expected types of returned columns
            ColumnTyp::Int,
            ColumnTyp::Blob,
            ColumnTyp::Text,
        ],
    )?;
    println!("Retrieved values");

    let cock_column = res.get_int_column(0).unwrap();
    let ball_column = res.get_blob_column(1).unwrap();
    let piss_column = res.get_text_column(2).unwrap();
    println!("{cock_column:?}");
    println!("{ball_column:?}");
    println!("{piss_column:?}");
    Ok(())
}
