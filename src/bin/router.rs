use std::sync::Arc;
use std::sync::Mutex;
use zmq::Context;
use zmq::Message;
use serde_json::{Value, json};
use uuid::Uuid;
use std::collections::HashMap;
use shopping_list::hash::hash_ring::HashRing;
use shopping_list::server::Server;



pub struct Router {
    context: zmq::Context,
    main_socket: zmq::Socket,
    pub_socket: zmq::Socket,
    list_server_map: HashMap<String, Vec<String>>,
    servers: Arc<Mutex<HashMap<String, String>>>,
    hash_ring: HashRing,
} 

    fn main() {
        let mut router = Router::new(3);
        router.handle_requests();
    }

impl Router {

    pub fn new(replicas: u32) -> Self {
        let context = Context::new();
        let main_socket = context.socket(zmq::REP).expect("Failed to create REP socket");
        main_socket.bind("tcp://*:5555").expect("Failed to bind socket");

        let pub_socket = context.socket(zmq::PUB).expect("Failed to create PUB socket");
        pub_socket.bind("tcp://*:5556").expect("Failed to bind PUB socket");

        //initialize list server map that maps a list_id to the servers it is stored on
        let list_server_map: HashMap<String, Vec<String>> = HashMap::new();
        let servers: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));

        let hash_ring = HashRing::new(replicas);

        Router {
            context,
            main_socket,
            pub_socket,
            list_server_map: HashMap::new(),
            servers: Arc::new(Mutex::new(HashMap::new())),
            hash_ring,
        }
    }

    pub fn add_server_to_ring(&mut self, server: Server) {
        self.hash_ring.add_server(server);
    }

    pub fn generate_unique_id() -> String {
        Uuid::new_v4().to_string()
    }

    pub fn handle_requests(&mut self) {
        loop {
            // Receive request from client
            let client_request = self.main_socket.recv_string(0).expect("Failed to receive request");

            // Parse the client request
            let client_request = client_request.unwrap_or_else(|_| "".to_string());
            if client_request.is_empty() {
                println!("Empty request body. Skipping.");
                continue;
            }

            println!("Received request: {}", client_request);

            // Attempt to parse the request
            let parsed_request: Value = match serde_json::from_str(&client_request) {
                Ok(json) => json,
                Err(err) => {
                    eprintln!("Invalid request format: {}", err);
                    self.main_socket
                        .send(Message::from("Invalid request format"), 0)
                        .expect("Failed to send error response");
                    continue;
                }
            };

            // Process the action in the request
            let action = parsed_request["action"].as_str().unwrap_or("");
            println!("Action is: {}", action);

            // Match the action and call the appropriate handler
            match action {
                "create_list" => {
                    let response = self.handle_create_list(&parsed_request);
                    self.send_response(response);
                }
                "access_list" => self.handle_access_list(&parsed_request),
                "add_item" => self.handle_add_item(&parsed_request),
                "remove_item" => self.handle_remove_item(&parsed_request),
                "remove_list" => self.handle_remove_list(&parsed_request),
                _ => {
                    eprintln!("Unknown action: {}", action);
                    self.main_socket
                        .send(Message::from("Unknown action"), 0)
                        .expect("Failed to send error response");
                }
            }
        }
    }

    fn handle_create_list(&mut self, request: &Value) -> Value {
        let unique_list_id = Router::generate_unique_id();
        let items: Vec<(String, u32)> = request["items"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|v| {
                let name = v["name"].as_str()?.to_string();
                let quantity = v["quantity"].as_u64()? as u32;
                Some((name, quantity))
            })
            .collect();

    
        /* if let Some(primary_server) = self.hash_ring.get_server(&unique_list_id) {
            let replicas = self.hash_ring.get_replicas(primary_server);

            println!("Primary server found: {}", primary_server);
            println!("Available servers: {:?}", self.servers.keys());
    
            let mut server_list = vec![primary_server.clone()];
            server_list.extend(replicas);
    
            self.list_server_map.insert(unique_list_id.clone(), server_list.clone());
            println!("List Server Map:");
            for (list_id, servers) in &self.list_server_map {
                println!("List ID: {}", list_id);
                for server in servers {
                    println!(" - {}", server);
                }
            }
    
            if let Some(server) = self.hash_ring.get_mut(primary_server) {
                server.add_list(unique_list_id.clone(), items.clone());
                println!("Server Debug:");
                server.debug_lists();
            } else {
                println!("Server not found");
            }
    
            json!({
                "status": "success",
                "message": "List created successfully",
                "unique_list_id": unique_list_id,
                "servers": server_list
            })
        } else {
            json!({
                "status": "error",
                "message": "No servers available"
            })
        } */
       return json!({
            "status": "success",
            "message": "List created successfully",
            "unique_list_id": unique_list_id
        });
    }
        
    
    

    fn handle_access_list(&self, request: &Value) {
        let unique_list_id = request["list_id"].as_str().unwrap_or("");
        let response = json!({
            "status": "success",
            "message": "Accessed list",
            "unique_list_id": unique_list_id
        });
        self.send_response(response);
    }

    fn handle_add_item(&self, request: &Value) {
        let item_name = request["item_name"].as_str().unwrap_or("");
        // let quantity be a integer value extracted from the request field "quantity"
        let quantity = request["quantity"].as_i64().unwrap_or(1);
        let item_id = "item_id"; // Placeholder for actual item ID logic
        let response = json!({
            "status": "success",
            "message": "Item added to list",
            "item_name": item_name,
            "item_id": item_id,
            "quantity": quantity
        });
        self.send_response(response);
    }

    fn handle_remove_item(&self, request: &Value) {
        let item_id = request["item_id"].as_str().unwrap_or("");
        let response = json!({
            "status": "success",
            "message": "Item removed from list",
            "item_id": item_id
        });
        self.send_response(response);
    }

    fn handle_remove_list(&self, request: &Value) {
        let list_id = request["list_id"].as_str().unwrap_or("");
        let response = json!({
            "status": "success",
            "message": "List removed successfully",
            "list_id": list_id
        });
        self.send_response(response);
    }

    fn send_response(&self, response: Value) {
        println!("Sending response: {}", response);
        self.main_socket
            .send(response.to_string().as_bytes(), 0)
            .expect("Failed to send response");

        println!("Response sent");
    }
}
