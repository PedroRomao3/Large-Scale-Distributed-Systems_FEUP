use crate::hash_ring;
use crate::hash_util;
use crate::user;
use crate::hash_ring::HashRing;
use crate::hash_ring::Server;
use zmq::Context;
use serde_json::{Value, json};
use std::collections::HashMap;
use zmq::DONTWAIT;

pub struct Router {
    context: zmq::Context,
    hash_ring: HashRing,
    main_socket: zmq::Socket,
}

impl Router {

    pub fn new(replicas: u32) -> Self {
        let context = Context::new();
        let main_socket = context.socket(zmq::ROUTER).expect("Failed to create socket");
        main_socket.bind("tcp://*:5555").expect("Failed to bind socket");
        //here
        let hash_ring = HashRing::new(replicas);

        Router {
            context,
            hash_ring,
            main_socket,
        }
    }

    pub fn add_server(&mut self, server_name: &str) {
        let server = Server { id: server_name.to_string() };
        self.hash_ring.add_server(server);
    }
    

    pub fn handle_requests(&self) {
        loop {
            // Attempt to receive a message, but skip if it's empty
            let message = self.main_socket.recv_multipart(DONTWAIT).unwrap_or_else(|_| vec![]);
    
            // Skip the loop iteration if no message was received
            if message.is_empty() {
                continue; // Skip if empty message, no logging here
            }
    
            // Debugging: Log the raw message
            println!("Received raw message: {:?}", message);
    
            // Ensure the message is valid (has at least two parts)
            if message.len() < 2 {
                println!("Malformed message received. Skipping.");
                continue;
            }
    
            let client_id = &message[0];
            println!("client ID is: {:?}", client_id);
            let client_request = String::from_utf8(message[2].clone()).unwrap_or_else(|_| "".to_string());
    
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
                        .send_multipart(&[client_id.clone(), b"Invalid request format".to_vec()], 0)
                        .expect("Failed to send error response");
                    continue;
                }
            };
            
            //as for now the requests reaches here.
            // Process the action in the request
            let action = parsed_request["action"].as_str().unwrap_or("");
            println!("Action is: {}", action);
            //parses the action properly
            match action {
                "login" => self.handle_login(client_id, &parsed_request),
                "create_account" => self.handle_create_account(client_id, &parsed_request),
                "create_list" => self.handle_create_list(client_id, &parsed_request),
                "access_list" => self.handle_access_list(client_id, &parsed_request),
                "add_item" => self.handle_add_item(client_id, &parsed_request),
                "remove_item" => self.handle_remove_item(client_id, &parsed_request),
                "remove_list" => self.handle_remove_list(client_id, &parsed_request),
                _ => {
                    eprintln!("Unknown action: {}", action);
                    self.main_socket
                        .send_multipart(&[client_id.clone(), b"Unknown action".to_vec()], 0)
                        .expect("Failed to send error response");
                }
            }
    
            // Add a short delay to avoid unnecessary CPU usage when no message is received
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    

    

    fn handle_login(&self, client_id: &[u8], request: &Value) {
        let username = request["username"].as_str().unwrap_or("");
        let _unique_user_id = request["unique_user_id"].as_str().unwrap_or("");
        let response = json!({
            "status": "success",
            "message": "Login successful",
            "username": username
        });
        self.send_response(client_id, response);
        println!("Sent response!");
    }

    fn handle_create_account(&self, client_id: &[u8], request: &Value) {
        let username = request["username"].as_str().unwrap_or("");
        println!("Username is: {}", username);
        //username is output properly
        // Implement logic to create the account and generate a unique_user_id
        let unique_user_id = hash_util::generate_unique_id(); // Placeholder


        
        let response = json!({
            "status": "success",
            "message": "Account created successfully",
            "username": username,
            "unique_user_id": unique_user_id
        });
        println!("Response is: {}", response);
        
        self.send_response(client_id, response);
    }

    fn handle_create_list(&self, client_id: &[u8], request: &Value) {
        let list_name = request["list_name"].as_str().unwrap_or("");
        let unique_user_id = request["unique_user_id"].as_str().unwrap_or("");
        
        // Implement logic to create the list
        let unique_list_id = "unique_list_id"; // Placeholder
        
        let response = json!({
            "status": "success",
            "message": "List created successfully",
            "list_name": list_name,
            "unique_list_id": unique_list_id
        });
        
        self.send_response(client_id, response);
    }

    fn handle_access_list(&self, client_id: &[u8], request: &Value) {
        let unique_list_id = request["unique_list_id"].as_str().unwrap_or("");
        
        // Implement logic to access the list
        let response = json!({
            "status": "success",
            "message": "Accessed list",
            "unique_list_id": unique_list_id
        });
        
        self.send_response(client_id, response);
    }

    fn handle_add_item(&self, client_id: &[u8], request: &Value) {
        let list_id = request["list_id"].as_str().unwrap_or("");
        let item_name = request["item_name"].as_str().unwrap_or("");
        
        // Implement logic to add an item to the list
        let item_id = "item_id"; // Placeholder
        
        let response = json!({
            "status": "success",
            "message": "Item added to list",
            "item_name": item_name,
            "item_id": item_id
        });
        
        self.send_response(client_id, response);
    }

    fn handle_remove_item(&self, client_id: &[u8], request: &Value) {
        let list_id = request["list_id"].as_str().unwrap_or("");
        let item_id = request["item_id"].as_str().unwrap_or("");
        
        // Implement logic to remove an item from the list
        let response = json!({
            "status": "success",
            "message": "Item removed from list",
            "item_id": item_id
        });
        
        self.send_response(client_id, response);
    }

    fn handle_remove_list(&self, client_id: &[u8], request: &Value) {
        let list_id = request["list_id"].as_str().unwrap_or("");
        
        // Implement logic to remove the list
        let response = json!({
            "status": "success",
            "message": "List removed successfully",
            "list_id": list_id
        });
        
        self.send_response(client_id, response);
    }

    fn send_response(&self, client_id: &[u8], response: Value) {
        self.main_socket
            .send_multipart(&[client_id.to_vec(), response.to_string().as_bytes().to_vec()], 0)
            .expect("Failed to send response");
    }
}
