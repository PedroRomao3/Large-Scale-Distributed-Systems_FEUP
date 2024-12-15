use serde_json::{json, Value};
use shopping_list::hash::hash_ring::{HashRing, Server, ServerId};
use shopping_list::types::Request;
use shopping_list::ListId;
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

            println!("Received request: {:?}", request);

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
        println!("Handling Access");
        println!("Request: {:?}", request);

        let (list_id, user_id) = if let Request::Access { list_id, user_id } = request {
            (list_id, user_id)
        } else {
            return Err("Invalid request type".into());
        };

        println!("Access list: {:?}", list_id);
        let list_id = ListId(Uuid::parse_str(list_id).map_err(|e| {
            println!("Failed to parse UUID: {}", e);
            e
        })?);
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
                    "user_id": user_id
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
                                        self.send_response_to_sender(client_id, &response_json);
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

    fn handle_poll_access(
        &mut self,
        routing_id: &[u8],
        request: &Request,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let list_id = if let Request::PollAccess { list_id } = request {
            list_id
        } else {
            return Err("Invalid request type".into());
        };

        let list_id = ListId(Uuid::parse_str(list_id)?);

        // Get servers without updating map
        if let Some(servers) = self.list_server_map.get(&list_id) {
            for server_id in servers {
                if let Some(socket) = self.server_sockets.get(server_id) {
                    let server_msg = json!({
                        "action": "access",
                        "list_id": list_id,
                    });

                    socket
                        .send_multipart(&[&[], server_msg.to_string().as_bytes()], zmq::DONTWAIT)?;

                    let mut items = [socket.as_poll_item(zmq::POLLIN)];
                    if zmq::poll(&mut items, 100)? > 0 && items[0].is_readable() {
                        if let Ok(response) = socket.recv_multipart(zmq::DONTWAIT) {
                            if let Ok(response_json) = serde_json::from_slice::<Value>(&response[1])
                            {
                                self.send_response_to_sender(routing_id, &response_json);
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
        // Silent fail for polling - client will retry
        Ok(())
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
