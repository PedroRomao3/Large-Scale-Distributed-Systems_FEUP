use rusqlite::{Connection, params};
use std::fs;
use std::path::PathBuf;
use std::error::Error;
use std::fmt;

#[derive(Debug)]
enum QueryError {
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            QueryError::Sqlite(e) => write!(f, "SQLite error: {}", e),
            QueryError::Io(e) => write!(f, "IO error: {}", e),
        }
    }
}

impl Error for QueryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            QueryError::Sqlite(e) => Some(e),
            QueryError::Io(e) => Some(e),
        }
    }
}

impl From<rusqlite::Error> for QueryError {
    fn from(err: rusqlite::Error) -> Self {
        QueryError::Sqlite(err)
    }
}

impl From<std::io::Error> for QueryError {
    fn from(err: std::io::Error) -> Self {
        QueryError::Io(err)
    }
}

fn main() -> Result<(), QueryError> {
    let db_dir = PathBuf::from("database/server_db");
    
    if !db_dir.exists() {
        println!("No database directory found at {:?}", db_dir);
        return Ok(());
    }

    for entry in fs::read_dir(db_dir)? {
        let entry = entry?;
        let path = entry.path();
        
        if path.extension().and_then(|s| s.to_str()) == Some("db") {
            println!("\nQuerying database: {:?}", path);
            
            let conn = Connection::open(&path)?;
            let mut stmt = conn.prepare("SELECT id, name, data FROM shopping_lists")?;
            let mut rows = stmt.query(params![])?;

            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let name: String = row.get(1)?;
                let data: String = row.get(2)?;
                println!("ID: {}, Name: {}, Data: {}", id, name, data);
            }
        }
    }

    Ok(())
}