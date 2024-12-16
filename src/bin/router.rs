use serde_json::{json, Value};
use shopping_list::hash::hash_ring::{HashRing, Server, ServerId};
use shopping_list::types::Request;
use shopping_list::ListId;
use shopping_list::NamedShoppingList;
use std::collections::HashMap;
use uuid::Uuid;
use zmq::Context;

pub struct Router {
    context: zmq::Context,
    client_socket: zmq::Socket,
    server_sockets: HashMap<ServerId, zmq::Socket>,
    list_server_map: HashMap<ListId, Vec<ServerId>>,
    hash_ring: HashRing,
}

impl Router {
    pub fn new(replicas: u32) -> Self {
        let context = Context::new();
        let client_socket = context
            .socket(zmq::ROUTER)
            .expect("Failed to create ROUTER socket");
        client_socket
            .bind("tcp://*:5555")
            .expect("Failed to bind client socket");

        Router {
            context,
            client_socket,
            server_sockets: HashMap::new(),
            list_server_map: HashMap::new(),
            hash_ring: HashRing::new(replicas),
        }
    }

    /* pub fn add_server(&mut self, addr: &str) -> Result<(), Box<dyn std::error::Error>> {
        let server = Server::new();
        let server_id = server.id.clone();

        let socket = self.context.socket(zmq::DEALER)?;
        socket.connect(addr)?;

        self.server_sockets.insert(server_id.clone(), socket);
        self.hash_ring.add_server(server);
        Ok(())
    } */

    pub fn handle_requests(&mut self) {
        loop {
            let msg = self
                .client_socket
                .recv_multipart(0)
                .expect("Failed to receive message");

            let routing_id = msg[0].clone();
            let request = match String::from_utf8(msg[1].clone()) {
                Ok(req) => req,
                Err(_) => {
                    self.send_error_to_sender(&routing_id, "Invalid UTF-8");
                    continue;
                }
            };

            let request: Request = match serde_json::from_str(&request) {
                Ok(req) => req,
                Err(e) => {
                    self.send_error_to_sender(&routing_id, &format!("Invalid JSON: {}", e));
                    continue;
                }
            };

            if let Err(e) = match request {
                Request::Create { .. } => self.handle_create_list(&routing_id, &request),
                Request::Access { .. } => self.handle_access_list(&routing_id, &request),
                Request::Update { .. } => self.handle_update_list(&routing_id, &request),
                Request::PollAccess { .. } => self.handle_poll_access(&routing_id, &request),
                Request::Register { .. } => self.handle_register_server(&routing_id, &request),
            } {
                self.send_error_to_sender(&routing_id, &e.to_string());
            }
        }
    }

    fn handle_register_server(
        &mut self,
        server_routing_id: &[u8],
        request: &Request,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (server_id_str, address) = if let Request::Register { server_id, address } = request {
            (server_id, address)
        } else {
            return Err("Invalid request type".into());
        };

        let uuid = Uuid::parse_str(server_id_str)?;
        let server_id = ServerId::from_uuid(uuid);

        let socket = self.context.socket(zmq::DEALER)?;
        socket.connect(address)?;

        println!("Socket connected successfully");

        self.server_sockets.insert(server_id.clone(), socket);
        self.hash_ring.add_server(Server { id: server_id });

        // Send success response
        let response = json!({
            "status": "success",
            "message": "Server registered successfully"
        });

        self.send_response_to_sender(server_routing_id, &response);

        println!("Registered server: {}", address);
        Ok(())
    }

    fn handle_create_list(
        &mut self,
        client_id: &[u8],
        request: &Request,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Match on Request enum variant
        if let Request::Create { list, user_id } = request {
            let list_id = list.get_id();

            println!("Shopping list: {:?}", list);
            println!(
                "Hash Ring number of servers: {:?}",
                self.hash_ring.servers.len()
            );

            let servers = self
                .hash_ring
                .get_servers_for_key(&list_id, 3)
                .ok_or("No servers available")?;

            self.list_server_map
                .insert(list_id.clone(), servers.clone());

            println!("Current list_server map: {:?}", self.list_server_map);

            for server_id in servers {
                if let Some(socket) = self.server_sockets.get(&server_id) {
                    let server_msg = json!({
                        "action": "create",
                        "list": list,
                        "user_id": user_id,
                    });

                    socket.send_multipart(&[&[], server_msg.to_string().as_bytes()], 0)?;
                    let mut items = [socket.as_poll_item(zmq::POLLIN)];
                    if zmq::poll(&mut items, 5000)? > 0 && items[0].is_readable() {
                        let _ = socket.recv_multipart(0)?;
                    }
                }
            }

            let response = json!({
                "status": "success",
                "list_id": list_id,
                "message": "List created and distributed"
            });

            self.send_response_to_sender(client_id, &response);
            Ok(())
        } else {
            Err("Invalid request type".into())
        }
    }

    fn handle_access_list(
        &mut self,
        client_id: &[u8],
        request: &Request,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (list_id, user_id) = if let Request::Access { list_id, user_id } = request {
            (list_id, user_id)
        } else {
            return Err("Invalid request type".into());
        };

        println!("Looking up list: {}", list_id);
        let list_id = ListId(Uuid::parse_str(list_id)?);

        // Get servers first
        let servers = match self.get_servers_for_list(&list_id) {
            Ok(s) if !s.is_empty() => s,
            _ => {
                println!("No servers found for list");
                return Err("No servers available".into());
            }
        };

        println!("Found {} servers for list", servers.len());

        // Try each server once
        for server_id in &servers {
            println!("Trying server: {:?}", server_id);
            match self.try_get_list_from_server(server_id, &list_id, user_id) {
                Ok(Some(response)) => {
                    println!("Got response from server");
                    self.send_response_to_sender(client_id, &response);
                    return Ok(());
                }
                Ok(None) => println!("Server returned no data"),
                Err(e) => println!("Server error: {}", e),
            }
        }

        // Only reach here if all servers failed
        println!("All servers failed");
        Err("No servers available".into())
    }

    fn get_servers_for_list(
        &mut self,
        list_id: &ListId,
    ) -> Result<Vec<ServerId>, Box<dyn std::error::Error>> {
        match self.list_server_map.get(list_id) {
            Some(servers) => Ok(servers.clone()),
            None => {
                let servers = self
                    .hash_ring
                    .get_servers_for_key(list_id, 3)
                    .ok_or("List not found")?;
                self.list_server_map
                    .insert(list_id.clone(), servers.clone());
                Ok(servers)
            }
        }
    }

    fn try_get_list_from_server(
        &self,
        server_id: &ServerId,
        list_id: &ListId,
        user_id: &str,
    ) -> Result<Option<Value>, Box<dyn std::error::Error>> {
        let socket = match self.server_sockets.get(server_id) {
            Some(s) => s,
            None => return Ok(None),
        };

        let mut dropped_count = 0;
        while let Ok(msg) = socket.recv_multipart(zmq::DONTWAIT) {
            dropped_count += 1;
            println!("Dropped message {}", dropped_count);
            println!("Number of frames: {}", msg.len());

            for (i, frame) in msg.iter().enumerate() {
                println!("Frame {}: Size={}", i, frame.len());
                if let Ok(content) = String::from_utf8(frame.clone()) {
                    println!("Frame {} content: {}", i, content);
                    if let Ok(json) = serde_json::from_str::<Value>(&content) {
                        println!("Frame {} JSON: {:#?}", i, json);
                    }
                } else {
                    println!("Frame {} contains binary data", i);
                }
            }
            println!("-------------------");
        }

        if dropped_count > 0 {
            println!("Total dropped messages: {}", dropped_count);
        }

        // Add request_id for correlation
        let request_id = Uuid::new_v4().to_string();
        let server_msg = json!({
            "request_id": request_id,
            "action": "access",
            "list_id": list_id,
            "user_id": user_id
        });

        println!("Sending request to server: {:?}", server_msg);
        socket.send_multipart(&[&[], server_msg.to_string().as_bytes()], 0)?;

        let mut items = [socket.as_poll_item(zmq::POLLIN)];
        if zmq::poll(&mut items, 5000)? > 0 && items[0].is_readable() {
            println!("Got poll event");
            let response = socket.recv_multipart(0)?;
            println!("Raw response len: {}", response.len());

            if response.len() > 1 {
                println!("Response data: {}", String::from_utf8_lossy(&response[1]));
                let response_json: Value = serde_json::from_slice(&response[1])?;
                // Verify both list and matching request_id
                if response_json.get("list").is_some()
                    && response_json.get("request_id") == Some(&Value::String(request_id))
                {
                    println!("Valid list response with matching request_id");
                    return Ok(Some(response_json));
                } else {
                    println!("No list field or mismatched request_id in response");
                }
            }
        }

        Ok(None)
    }

    fn handle_poll_access(
        &mut self,
        routing_id: &[u8],
        request: &Request,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (list_id, initial_list) = if let Request::PollAccess { list_id, list } = request {
            (list_id, list)
        } else {
            return Err("Invalid request type".into());
        };

        let list_id = ListId(Uuid::parse_str(list_id)?);
        let mut merged_list = initial_list.as_ref().map(|list| list.clone());

        let servers = match self.list_server_map.get(&list_id) {
            Some(s) => s,
            None => return Ok(()), // Silent fail for polling
        };

        // Get and merge lists from all servers
        for server_id in servers {
            if let Some(server_list) = self.get_list_from_server(server_id, &list_id)? {
                match merged_list.as_mut() {
                    Some(current) => current.merge(&server_list),
                    None => merged_list = Some(server_list),
                }
            }
        }

        // If we have a merged list, update servers and respond to client
        if let Some(final_list) = merged_list {
            // Update all servers with final state
            for server_id in servers {
                if let Some(socket) = self.server_sockets.get(server_id) {
                    let update_msg = json!({
                        "action": "update",
                        "list": final_list,
                        "request_id": Uuid::new_v4().to_string()
                    });

                    // Send update and wait for acknowledgment
                    socket.send_multipart(&[&[], update_msg.to_string().as_bytes()], 0)?;

                    // Clear response to maintain socket state
                    let mut items = [socket.as_poll_item(zmq::POLLIN)];
                    if zmq::poll(&mut items, 1000)? > 0 {
                        let _ = socket.recv_multipart(0)?;
                    }
                }
            }
            // Send response to client with request_id
            let request_id = Uuid::new_v4().to_string();
            let response = json!({
                "status": "success",
                "list": final_list,
                "request_id": request_id,
            });
            self.send_response_to_sender(routing_id, &response);
        }

        Ok(())
    }
    fn get_list_from_server(
        &self,
        server_id: &ServerId,
        list_id: &ListId,
    ) -> Result<Option<NamedShoppingList>, Box<dyn std::error::Error>> {
        let socket = match self.server_sockets.get(server_id) {
            Some(s) => s,
            None => return Ok(None),
        };

        let server_msg = json!({
            "action": "access",
            "list_id": list_id,
        });

        socket.send_multipart(&[&[], server_msg.to_string().as_bytes()], zmq::DONTWAIT)?;

        let mut items = [socket.as_poll_item(zmq::POLLIN)];
        if !(zmq::poll(&mut items, 100)? > 0 && items[0].is_readable()) {
            return Ok(None);
        }

        let response = match socket.recv_multipart(zmq::DONTWAIT) {
            Ok(r) => r,
            Err(_) => return Ok(None),
        };

        let response_json: Value = match serde_json::from_slice(&response[1]) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };

        Ok(response_json
            .get("list")
            .and_then(|l| serde_json::from_value::<NamedShoppingList>(l.clone()).ok()))
    }
    fn handle_update_list(
        &mut self,
        client_id: &[u8],
        request: &Request,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (list, user_id) = if let Request::Update { list, user_id } = request {
            (list, user_id)
        } else {
            return Err("Invalid request type".into());
        };

        let list_id = list.get_id();
        let servers = self
            .list_server_map
            .get(&list_id)
            .ok_or("List not found")?
            .clone();

        let mut success_count = 0;

        for server_id in &servers {
            if let Some(socket) = self.server_sockets.get(server_id) {
                let server_msg = json!({
                    "action": "update",
                    "list": list,
                    "user_id": user_id,
                });

                socket.send_multipart(&[&[], server_msg.to_string().as_bytes()], 0)?;

                let mut items = [socket.as_poll_item(zmq::POLLIN)];
                if zmq::poll(&mut items, 5000)? > 0 && items[0].is_readable() {
                    let response = socket.recv_multipart(0)?;
                    if response.len() > 0 {
                        let ack: Value = serde_json::from_slice(&response[1])?;
                        if ack["status"] == "success" {
                            success_count += 1;
                        }
                    }
                }
            }
        }
        if success_count > servers.len() / 2 {
            let response = json!({
                "status": "success",
                "message": "List updated"
            });
            self.send_response_to_sender(client_id, &response);
            Ok(())
        } else {
            Err("Failed to get quorum acknowledgment".into())
        }
    }

    fn send_response_to_sender(&self, routing_id: &[u8], response: &Value) {
        self.client_socket
            .send_multipart(&[routing_id, &[], response.to_string().as_bytes()], 0)
            .expect("Failed to send response");
    }

    fn send_error_to_sender(&self, client_id: &[u8], error: &str) {
        let response = json!({
            "status": "error",
            "message": error,
        });
        self.send_response_to_sender(client_id, &response);
    }
}

fn main() {
    let mut router = Router::new(1);

    println!("Router started on port 5555. Connected to servers.");
    router.handle_requests();
}
