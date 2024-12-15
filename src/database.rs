use rusqlite::{params, Connection, Result};
use rusqlite::OptionalExtension;
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct ServerDatabase {
    conn: Arc<Mutex<Connection>>,
}

impl ServerDatabase {
    // Initialize a database for a server
    pub fn new(db_path: &str) -> Result<Self> {
        let conn = Connection::open(db_path)?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS shopping_lists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                data TEXT NOT NULL
            )",
            [],
        )?;
        Ok(ServerDatabase { conn: Arc::new(Mutex::new(conn)) })
    }

    // Insert a new list
    pub fn insert_list(&self, list_id: &str, name: &str, data: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO shopping_lists (id, name, data) VALUES (?1, ?2, ?3)",
            params![list_id, name, data],
        )?;
        Ok(())
    }

    // Update an existing list
    pub fn update_list(&self, list_id: &str, data: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE shopping_lists SET data = ?1 WHERE id = ?2",
            params![data, list_id],
        )?;
        Ok(())
    }

    // Retrieve a list by ID
    pub fn get_list(&self, list_id: &str) -> Result<Option<(String, String)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT name, data FROM shopping_lists WHERE id = ?1")?;
        let mut rows = stmt.query(params![list_id])?;

        if let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            let data: String = row.get(1)?;
            Ok(Some((name, data)))
        } else {
            Ok(None)
        }
    }

    // Delete a list by ID
    pub fn delete_list(&self, list_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM shopping_lists WHERE id = ?1", params![list_id])?;
        Ok(())
    }
}