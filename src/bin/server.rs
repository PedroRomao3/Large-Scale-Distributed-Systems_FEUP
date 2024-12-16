use serde_json::{json, Value};
use shopping_list::database::ServerDatabase;
use shopping_list::types::Request;
use shopping_list::{FileBackedShoppingList, ListId, NamedShoppingList};
use std::collections::HashMap;
use std::env;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use uuid::Uuid;
use zmq::{Context, Socket};

#[derive(Debug, Clone, Hash, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct ServerId(Uuid);

impl ServerId {
    fn new() -> Self {
        ServerId(Uuid::new_v4())
    }

    fn to_string(&self) -> String {
        self.0.to_string()
    }

    pub fn from_string(id: &str) -> Result<Self, uuid::Error> {
        Uuid::parse_str(id).map(ServerId)
    }

    pub fn save(&self, path: &Path) -> Result<(), std::io::Error> {
        let data = serde_json::to_string(self)?;
        fs::write(path, data)
    }

    pub fn load(path: &Path) -> Result<Self, std::io::Error> {
        let data = fs::read_to_string(path)?;
        let server_id: ServerId = serde_json::from_str(&data)?;
        Ok(server_id)
    }
}

#[derive(Debug)]
pub enum ServerError {
    Network(zmq::Error),
    Serialization(serde_json::Error),
    Io(std::io::Error),
}
impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ServerError::Network(e) => write!(f, "Network error: {}", e),
            ServerError::Serialization(e) => write!(f, "Serialization error: {}", e),
            ServerError::Io(e) => write!(f, "IO error: {}", e),
        }
    }
}

// Implement Error trait
impl Error for ServerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ServerError::Network(e) => Some(e),
            ServerError::Serialization(e) => Some(e),
            ServerError::Io(e) => Some(e),
        }
    }
}

impl From<std::io::Error> for ServerError {
    fn from(err: std::io::Error) -> Self {
        ServerError::Io(err)
    }
}

impl From<zmq::Error> for ServerError {
    fn from(err: zmq::Error) -> Self {
        ServerError::Network(err)
    }
}

impl From<serde_json::Error> for ServerError {
    fn from(err: serde_json::Error) -> Self {
        ServerError::Serialization(err)
    }
}

pub struct CrdtServer {
    socket: Socket,
    lists: Arc<Mutex<HashMap<ListId, FileBackedShoppingList<NamedShoppingList>>>>,
    server_id: ServerId,
    db: ServerDatabase,
}

impl CrdtServer {
    pub fn new(port: &str) -> Result<Self, ServerError> {
        let context = Context::new();
        let socket = context.socket(zmq::REP)?;
        socket.bind(&format!("tcp://127.0.0.1:{}", port))?;

        println!("Server binding to port {}", port);

        // Create DEALER socket for registration
        let dealer_socket = context.socket(zmq::DEALER)?;
        dealer_socket.connect("tcp://localhost:5555")?;

        // Determine the server state and database paths
        let server_state_dir = PathBuf::from("database/server_state");
        let server_state_path = server_state_dir.join(format!("server_state_{}.json", port));
        let db_dir = PathBuf::from("database/server_db");
        let db_path = db_dir.join(format!("server_{}.db", port));

        // Ensure directories exist
        fs::create_dir_all(&server_state_dir)?;
        fs::create_dir_all(&db_dir)?;

        // Check for existing server state
        let server_id = if server_state_path.exists() {
            ServerId::load(&server_state_path)?
        } else {
            let new_server_id = ServerId::new();
            new_server_id.save(&server_state_path)?;
            new_server_id
        };

        // Create registration request using enum
        let registration_req = Request::Register {
            server_id: server_id.to_string(),
            address: format!("tcp://127.0.0.1:{}", port),
        };

        // Serialize and send request
        let request_bytes = serde_json::to_vec(&registration_req)?;
        dealer_socket.send_multipart(&[&request_bytes], 0)?;

        // Wait for response
        let mut items = [dealer_socket.as_poll_item(zmq::POLLIN)];
        if zmq::poll(&mut items, 5000)? > 0 && items[0].is_readable() {
            let response = dealer_socket.recv_multipart(0)?;
            if response.len() > 1 {
                let response: Value = serde_json::from_slice(&response[1])?;
                if response["status"] != "success" {
                    return Err(ServerError::Network(zmq::Error::EAGAIN));
                }
            }
        } else {
            return Err(ServerError::Network(zmq::Error::EAGAIN));
        }
        // Initialize the database
        let db =
            ServerDatabase::new(db_path.to_str().unwrap()).expect("Failed to initialize database");

        Ok(CrdtServer {
            socket,
            lists: Arc::new(Mutex::new(HashMap::new())),
            server_id,
            db,
        })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        println!("Server {} running...", self.server_id.to_string());

        // Clone the Arc<Mutex<>> to move into the thread
        let lists_clone = Arc::clone(&self.lists);
        let db_clone = self.db.clone();

        // Spawn a background thread for periodic updates
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_secs(60)); // Adjust the duration as needed

                let lists = lists_clone.lock().unwrap();
                for (list_id, list) in lists.iter() {
                    let list_data = serde_json::to_string(list.get_list()).unwrap();
                    db_clone
                        .update_list(&list_id.to_string(), &list_data)
                        .unwrap();
                }
                println!("Periodic update completed.");
            }
        });

        loop {
            // Handle ZMQ message reception properly
            let message = self.socket.recv_msg(0)?;
            let request = String::from_utf8(message.to_vec())?;

            let request: Value = match serde_json::from_str(&request) {
                Ok(req) => req,
                Err(e) => {
                    self.send_error(&format!("Invalid JSON: {}", e))?;
                    continue;
                }
            };

            println!("Received request on server: {}", request);

            let result = match request["action"].as_str() {
                Some("create") => self.handle_create(&request),
                Some("update") => self.handle_update(&request),
                Some("access") => self.handle_access(&request),
                _ => self.send_error("Unknown action"),
            };

            if let Err(e) = result {
                self.send_error(&e.to_string())?;
            }
        }
    }

    
    fn handle_create(&mut self, request: &Value) -> Result<(), Box<dyn std::error::Error>> {
        let list: NamedShoppingList = serde_json::from_value(request["list"].clone())?;
        let list_id = list.get_id();

        // Specify the path to the local storage directory
        let local_storage_dir = PathBuf::from("local_storage");
        fs::create_dir_all(&local_storage_dir)?;

        let filename = local_storage_dir.join(format!("{}.json", list_id.to_string()));
        let file_backed_list = FileBackedShoppingList::new(list.clone(), filename);

        let mut lists = self.lists.lock().unwrap();
        lists.insert(list_id.clone(), file_backed_list);

        // Save to database
        let list_data = serde_json::to_string(&list)?;
        self.db
            .insert_list(&list_id.to_string(), list.get_name(), &list_data)?;

        let response = json!({
            "status": "success",
            "message": "List created"
        });

        self.socket.send(&response.to_string(), 0)?;
        Ok(())
    }

    fn handle_update(&mut self, request: &Value) -> Result<(), Box<dyn std::error::Error>> {
        let list: NamedShoppingList = serde_json::from_value(request["list"].clone())?;
        let list_id = list.get_id();
        let request_id = request["request_id"].as_str().unwrap_or("");

        let mut lists = self.lists.lock().unwrap();
        if let Some(file_backed_list) = lists.get_mut(&list_id) {
            // Update in-memory CRDT
            file_backed_list.get_list_mut().merge(&list);

            // Save to file
            file_backed_list.save()?;

            // Save to database
            let list_data = serde_json::to_string(file_backed_list.get_list())?;
            self.db.update_list(&list_id.to_string(), &list_data)?;

            let response = json!({
                "status": "success",
                "message": "List updated",
                "request_id": request_id,  // Include request_id
                "list": file_backed_list.get_list()  // Send back merged list
            });

            self.socket.send(&response.to_string(), 0)?;
            Ok(())
        } else {
            // List not found in memory, try database
            drop(lists);
            if let Some((_, data)) = self.db.get_list(&list_id.to_string())? {
                let mut current_list: NamedShoppingList = serde_json::from_str(&data)?;
                current_list.merge(&list); // Merge incoming changes

                // Create new file backed list
                let local_storage_dir = PathBuf::from("local_storage");
                fs::create_dir_all(&local_storage_dir)?;
                let filename = local_storage_dir.join(format!("{}.json", list_id.to_string()));
                let file_backed_list = FileBackedShoppingList::new(current_list.clone(), filename);

                // Update memory and database
                let mut lists = self.lists.lock().unwrap();
                lists.insert(list_id.clone(), file_backed_list);
                let list_data = serde_json::to_string(&current_list)?;
                self.db.update_list(&list_id.to_string(), &list_data)?;

                let response = json!({
                    "status": "success",
                    "message": "List updated",
                    "request_id": request_id,
                    "list": current_list
                });

                self.socket.send(&response.to_string(), 0)?;
                Ok(())
            } else {
                Err("List not found".into())
            }
        }
    }

    fn handle_access(&mut self, request: &Value) -> Result<(), Box<dyn std::error::Error>> {
        let list_id: ListId = serde_json::from_value(request["list_id"].clone())?;
        let request_id = request["request_id"].as_str().unwrap_or(""); // Extract request_id

        let local_storage_dir = PathBuf::from("local_storage");
        fs::create_dir_all(&local_storage_dir)?;

        let lists = self.lists.lock().unwrap();
        if let Some(file_backed_list) = lists.get(&list_id) {
            let response = json!({
                "status": "success",
                "list": file_backed_list.get_list(),
                "request_id": request_id  // Include in response
            });

            self.socket.send(&response.to_string(), 0)?;
            Ok(())
        } else {
            // Database fallback
            drop(lists);
            if let Some((_, data)) = self.db.get_list(&list_id.to_string())? {
                let list: NamedShoppingList = serde_json::from_str(&data)?;

                let filename = local_storage_dir.join(format!("{}.json", list_id.to_string()));
                let file_backed_list = FileBackedShoppingList::new(list.clone(), filename);

                let mut lists = self.lists.lock().unwrap();
                lists.insert(list_id.clone(), file_backed_list);

                let response = json!({
                    "status": "success",
                    "list": list,
                    "request_id": request_id  // Include in response
                });

                self.socket.send(&response.to_string(), 0)?;
                Ok(())
            } else {
                let response = json!({
                    "status": "error",
                    "message": "List not found",
                    "request_id": request_id  // Include in error response
                });
                self.socket.send(&response.to_string(), 0)?;
                Ok(())
            }
        }
    }

    fn send_error(&self, message: &str) -> Result<(), Box<dyn std::error::Error>> {
        let response = json!({
            "status": "error",
            "message": message
        });

        self.socket.send(&response.to_string(), 0)?;
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <port>", args[0]);
        std::process::exit(1);
    }

    let mut server = CrdtServer::new(&args[1])?;
    server.run()
}
