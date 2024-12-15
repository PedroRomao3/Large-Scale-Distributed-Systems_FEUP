use rusqlite::{params, Connection, Result};
use std::env;
use std::path::PathBuf;

fn main() -> Result<()> {
    // Get the port from command-line arguments
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <port>", args[0]);
        std::process::exit(1);
    }
    let port = &args[1];

    // Specify the path to the database file
    let db_path = PathBuf::from(format!("database/server_db/server_{}.db", port));

    // Open a connection to the database
    let conn = Connection::open(db_path)?;

    // Query the shopping lists
    let mut stmt = conn.prepare("SELECT id, name, data FROM shopping_lists")?;
    let mut rows = stmt.query(params![])?;

    // Print the results
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let name: String = row.get(1)?;
        let data: String = row.get(2)?;
        println!("ID: {}, Name: {}, Data: {}", id, name, data);
    }

    Ok(())
}