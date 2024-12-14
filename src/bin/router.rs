use serde_json::{json, Value};
use shopping_list::hash::hash_ring::{HashRing, Server, ServerId};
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

            if msg[1].len() < 3 {
                println!("Invalid message format");
                continue;
            }

            let client_id = msg[0].clone();
            let request = match String::from_utf8(msg[1].clone()) {
                Ok(req) => req,
                Err(_) => continue,
            };

            let parsed_request: Value = match serde_json::from_str(&request) {
                Ok(json) => json,
                Err(e) => {
                    self.send_error_to_client(&client_id, &format!("Invalid JSON: {}", e));
                    continue;
                }
            };

            println!("Received request: {}", parsed_request);

            if let Err(e) = match parsed_request["action"].as_str() {
                Some("register") => self.handle_register_server(&parsed_request),
                Some("create") => self.handle_create_list(&client_id, &parsed_request),
                Some("update") => self.handle_update_list(&client_id, &parsed_request),
                Some("access") => self.handle_access_list(&client_id, &parsed_request),
                _ => Err("Unknown action".into()),
            } {
                self.send_error_to_client(&client_id, &e.to_string());
            }
        }
    }

    fn handle_register_server(
        &mut self,
        request: &Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Get and validate server_id
        let server_id_str = request["server_id"].as_str().ok_or_else(|| {
            println!("Missing server_id in request");
            "Missing server_id"
        })?;

        let uuid = Uuid::parse_str(server_id_str).map_err(|e| {
            println!("Failed to parse UUID: {}", e);
            e
        })?;

        let server_id = ServerId::from_uuid(uuid);

        // Get and validate address
        let address = request["address"].as_str().ok_or_else(|| {
            println!("Missing address in request");
            "Missing address"
        })?;

        // Create socket
        let socket = match self.context.socket(zmq::DEALER) {
            Ok(s) => s,
            Err(e) => {
                println!("Failed to create DEALER socket: {}", e);
                return Err(e.into());
            }
        };

        // Connect socket
        if let Err(e) = socket.connect(address) {
            println!("Failed to connect to {}: {}", address, e);
            return Err(e.into());
        }

        println!("Socket connected successfully");

        // Update state
        self.server_sockets.insert(server_id.clone(), socket);
        self.hash_ring.add_server(Server { id: server_id });

        println!("Registered server: {}", address);
        Ok(())
    }

    fn handle_create_list(
        &mut self,
        client_id: &[u8],
        request: &Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        //does reach here

        let list: NamedShoppingList = serde_json::from_value(request["list"].clone())?;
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

        //but does not here
        println!("Current list_server map: {:?}", self.list_server_map);

        for server_id in servers {
            if let Some(socket) = self.server_sockets.get(&server_id) {
                let server_msg = json!({
                    "action": "create",
                    "list_id": list_id,
                    "list": list,
                    "user_id": request["user_id"],
                });

                socket.send_multipart(&[&[], server_msg.to_string().as_bytes()], 0)?;
                let mut items = [socket.as_poll_item(zmq::POLLIN)];
                if zmq::poll(&mut items, 5000)? > 0 && items[0].is_readable() {
                    let _ = socket.recv_multipart(0)?; // Read and discard response TODO: Check response
                }
            }
        }

        let response = json!({
            "status": "success",
            "list_id": list_id,
            "message": "List created and distributed"
        });

        self.send_response_to_client(client_id, &response);
        Ok(())
    }

    fn handle_update_list(
        &mut self,
        client_id: &[u8],
        request: &Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let list: NamedShoppingList = serde_json::from_value(request["list"].clone())?;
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
                    "list_id": list_id,
                    "list": list,
                    "user_id": request["user_id"]
                });

                socket.send_multipart(&[ &[], server_msg.to_string().as_bytes()], 0)?;

                let mut items = [socket.as_poll_item(zmq::POLLIN)];
                if zmq::poll(&mut items, 5000)? > 0 && items[0].is_readable() {
                    let response = socket.recv_multipart(0)?;
                    if response.len() > 0 {
                        let ack: Value = serde_json::from_slice(&response[0])?;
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
            self.send_response_to_client(client_id, &response);
            Ok(())
        } else {
            Err("Failed to get quorum acknowledgment".into())
        }
    }

    fn handle_access_list(
        &mut self,
        client_id: &[u8],
        request: &Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        println!("Handling Access");
        println!("Request: {:?}", request);

        let list_id: ListId = match serde_json::from_value(request["list_id"].clone()) {
            Ok(id) => {
                println!("Successfully parsed list_id");
                id
            }
            Err(e) => {
                println!("Failed to parse list_id: {}", e);
                return Err(e.into());
            }
        };

        println!("Access list: {:?}", list_id);
        let servers = match self.list_server_map.get(&list_id) {
            Some(servers) => servers.clone(),
            None => match self.hash_ring.get_servers_for_key(&list_id, 3) {
                Some(s) => {
                    let servers = s.clone();
                    self.list_server_map
                        .insert(list_id.clone(), servers.clone());
                    servers
                }
                None => return Err("List not found".into()),
            },
        };

        for server_id in &servers {
            if let Some(socket) = self.server_sockets.get(server_id) {
                let server_msg = json!({
                    "action": "access",
                    "list_id": list_id,
                    "user_id": request["user_id"]
                });

                socket.send_multipart(&[&[], server_msg.to_string().as_bytes()], 0)?;
                println!("Sent access to :: {:?}", server_id);

                let mut items = [socket.as_poll_item(zmq::POLLIN)];
                let poll_result = zmq::poll(&mut items, 5000)?;

                if poll_result > 0 && items[0].is_readable() {
                    match socket.recv_multipart(0) {
                        Ok(response) => {
                            if !response.is_empty() {
                                match serde_json::from_slice::<Value>(&response[1]) {
                                    Ok(response_json) => {
                                        println!("Parsed JSON: {:?}", response_json);
                                        self.send_response_to_client(client_id, &response_json);
                                        return Ok(());
                                    }
                                    Err(e) => println!(
                                        "JSON parse error: {} for data: {:?}",
                                        e,
                                        String::from_utf8_lossy(&response[0])
                                    ),
                                }
                            } else {
                                println!("Empty response received");
                            }
                        }
                        Err(e) => println!("Receive error: {}", e),
                    }
                } else {
                    println!("Poll timeout or not readable");
                }
            }
        }
        println!("returning error");
        Err("No servers available".into())
    }

    fn send_response_to_client(&self, client_id: &[u8], response: &Value) {
        self.client_socket
            .send_multipart(&[client_id, &[], response.to_string().as_bytes()], 0)
            .expect("Failed to send response");
    }

    fn send_error_to_client(&self, client_id: &[u8], error: &str) {
        let response = json!({
            "status": "error",
            "message": error,
        });
        self.send_response_to_client(client_id, &response);
    }
}

fn main() {
    let mut router = Router::new(1);

    println!("Router started on port 5555. Connected to servers.");
    router.handle_requests();
}
