use rusqlite::{params, Connection, Result};
use rusqlite::OptionalExtension;
use std::path::Path;

pub struct ServerDatabase {
    conn: Connection,
}

impl ServerDatabase {
    // Initialize a database for a server
    pub fn new(db_path: &str) -> Result<Self> {
        if !Path::new(db_path).exists() {
            println!("Creating new database at {}", db_path);
        }

        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS list (
                id TEXT PRIMARY KEY,
                created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
            );

            CREATE TABLE IF NOT EXISTS item (
                id TEXT PRIMARY KEY,
                list_id TEXT,
                name TEXT NOT NULL,
                quantity INTEGER NOT NULL,
                created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
                FOREIGN KEY(list_id) REFERENCES list(id) ON DELETE CASCADE
            );
            ",
        )?;
        Ok(Self { conn })
    }

    // Insert a new list
    pub fn insert_list(&self, list_id: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO list (id) VALUES (?1)",
            params![list_id],
        )?;
        Ok(())
    }

    // Insert or update an item
    pub fn upsert_item(&self, item_id: &str, list_id: &str, name: &str, quantity: i32) -> Result<()> {
        let existing: Option<i32> = self.conn.query_row(
            "SELECT quantity FROM item WHERE id = ?1",
            params![item_id],
            |row| row.get(0),
        ).optional()?;

        if let Some(existing_quantity) = existing {
            self.conn.execute(
                "UPDATE item SET quantity = ?1 WHERE id = ?2",
                params![existing_quantity + quantity, item_id],
            )?;
        } else {
            self.conn.execute(
                "INSERT INTO item (id, list_id, name, quantity) VALUES (?1, ?2, ?3, ?4)",
                params![item_id, list_id, name, quantity],
            )?;
        }
        Ok(())
    }

    // Delete an item
    pub fn delete_item(&self, item_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM item WHERE id = ?1",
            params![item_id],
        )?;
        Ok(())
    }

    // Retrieve all items in a list
    pub fn get_items(&self, list_id: &str) -> Result<Vec<(String, i32)>> {
        let mut stmt = self.conn.prepare(
            "SELECT name, quantity FROM item WHERE list_id = ?1",
        )?;
        let rows = stmt.query_map(params![list_id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;

        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        Ok(items)
    }

    /* pub fn setup_server_databases(server_count: usize) -> Vec<ServerDatabase> {
        let mut databases = Vec::new();
    
        for i in 0..server_count {
            let db_path = format!("database/server_{}.db", i);
            let db = ServerDatabase::new(&db_path).expect("Failed to initialize database");
            databases.push(db);
        }
    
        databases
    } */
    
}
