use serde_json::{json, Value};
use shopping_list::{ListId, NamedShoppingList};
use std::collections::HashMap;
use std::env;
use uuid::Uuid;
use shopping_list::types::Request;
use zmq::{Context, Socket};
use std::error::Error;
use std::fmt;
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct ServerId(Uuid);

impl ServerId {
    fn new() -> Self {
        ServerId(Uuid::new_v4())
    }

    fn to_string(&self) -> String {
        self.0.to_string()
    }
}

#[derive(Debug)]
pub enum ServerError {
    Network(zmq::Error),
    Serialization(serde_json::Error),
}
impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ServerError::Network(e) => write!(f, "Network error: {}", e),
            ServerError::Serialization(e) => write!(f, "Serialization error: {}", e),
        }
    }
}

// Implement Error trait
impl Error for ServerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ServerError::Network(e) => Some(e),
            ServerError::Serialization(e) => Some(e),
        }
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
    lists: HashMap<ListId, NamedShoppingList>,
    server_id: ServerId,
}

impl CrdtServer {
    pub fn new(port: &str) -> Result<Self, ServerError> {
        let context = Context::new();
        let socket = context.socket(zmq::REP)?;
        socket.bind(&format!("tcp://127.0.0.1:{}", port))?;

        println!("Server binding to port {}", port);

        // Create DEALER socket for registration
        let dealer_socket = context.socket(zmq::DEALER)?;
        dealer_socket.connect("tcp://127.0.0.1:5555")?;

        // Generate server_id
        let server_id = ServerId::new();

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

        Ok(CrdtServer {
            socket,
            lists: HashMap::new(),
            server_id,
        })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        println!("Server {} running on socket...", self.server_id.to_string());

        loop {
            println!("Waiting for message...");
            let message = self.socket.recv_multipart(0)?;
            println!("Received raw message of size: {}", message.len());

            // for (i, part) in message.iter().enumerate() {
            //     if let Ok(str_part) = String::from_utf8(part.to_vec()) {
            //         println!("Part {}: {}", i, str_part);
            //     } else {
            //         println!("Part {}: (binary data)", i);
            //     }
            // }
            let request = match String::from_utf8(message[0].to_vec()) {
                Ok(req) => {
                    println!("Parsed message: {}", req);
                    req
                }
                Err(e) => {
                    println!("Failed to parse message as UTF-8: {}", e);
                    self.send_error("Invalid message encoding")?;
                    continue;
                }
            };

            let request: Value = match serde_json::from_str(&request) {
                Ok(req) => {
                    println!("Parsed JSON: {:?}", req);
                    req
                }
                Err(e) => {
                    println!("Failed to parse JSON: {}", e);
                    self.send_error(&format!("Invalid JSON: {}", e))?;
                    continue;
                }
            };

            println!("Processing action: {}", request["action"]);

            println!("Received request on server: {}", request);

            let result = match request["action"].as_str() {
                Some("create") => self.handle_create(&request),
                Some("update") => self.handle_update(&request),
                Some("access") => self.handle_access(&request),
                action => {
                    println!("Unknown action: {:?}", action);
                    self.send_error("Unknown action")
                }
            };

            if let Err(e) = result {
                println!("Error handling request: {}", e);
                self.send_error(&e.to_string())?;
            }
        }
    }

    fn handle_create(&mut self, request: &Value) -> Result<(), Box<dyn std::error::Error>> {
        let list: NamedShoppingList = serde_json::from_value(request["list"].clone())?;
        let list_id = list.get_id();

        self.lists.insert(list_id.clone(), list);

        let response = json!({
            "status": "success",
            "message": "List created"
        });

        self.socket.send(&response.to_string(), 0)?;
        println!("done");
        Ok(())
    }

    fn handle_update(&mut self, request: &Value) -> Result<(), Box<dyn std::error::Error>> {
        let list: NamedShoppingList = serde_json::from_value(request["list"].clone())?;
        let list_id = list.get_id();

        if let Some(current_list) = self.lists.get_mut(&list_id) {
            current_list.merge(&list);

            let response = json!({
                "status": "success",
                "message": "List updated"
            });

            self.socket.send(&response.to_string(), 0)?;
            Ok(())
        } else {
            Err("List not found".into())
        }
    }

    fn handle_access(&mut self, request: &Value) -> Result<(), Box<dyn std::error::Error>> {
        let list_id: ListId = serde_json::from_value(request["list_id"].clone())?;
        //print the id and the list
        println!("List ID: {:?}", list_id);
        println!("List: {:?}", self.lists.get(&list_id));
        if let Some(list) = self.lists.get(&list_id) {
            let response = json!({
                "status": "success",
                "list": list
            });

            self.socket.send(&response.to_string(), 0)?;
            Ok(())
        } else {
            Err("List not found".into())
        }
    }

    fn send_error(&self, message: &str) -> Result<(), Box<dyn std::error::Error>> {
        let response = json!({
            "status": "error",
            "message": message
        });

        println!("Sending error response: {}", response.to_string());
        self.socket
            .send_multipart(&[response.to_string().as_bytes()], 0)?;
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
