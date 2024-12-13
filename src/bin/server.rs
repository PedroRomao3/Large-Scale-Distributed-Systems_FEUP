use std::env;
use zmq::Context;

use shopping_list::server::Server;

fn main() {
    // get command-line arguments
    let args: Vec<String> = env::args().collect();

    if args.len() != 2 {
        eprintln!("Usage: cargo run --bin server <port>");
        std::process::exit(1);
    }

    let port = &args[1];

    println!("Server has been initialized on port {}", port);

    let _server = Server::new("server_id".to_string(), port.to_string());
    
    // TODO: initialize router
    // Router::add_server_to_ring(server);

    let _server = Server::new("server_id".to_string(), port.to_string());

    // Initialize ZeroMQ context and SUB socket
    let context = Context::new();
    let sub_socket = context.socket(zmq::SUB).expect("Failed to create SUB socket");
    sub_socket.connect(&format!("tcp://localhost:{}", port)).expect("Failed to connect to PUB socket");
    sub_socket.set_subscribe(b"").expect("Failed to subscribe");

    // Server logic to handle incoming messages
    loop {
        let message = sub_socket.recv_string(0).expect("Failed to receive message");
        let message = message.unwrap_or_else(|_| "".to_string());
        if message.is_empty() {
            println!("Empty message. Skipping.");
            continue;
        }

        println!("Received message: {}", message);

        // Handle the message (e.g., update the database, etc.)
    }

    // server logic goes here...
}