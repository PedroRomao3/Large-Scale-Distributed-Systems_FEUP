use std::env;

fn main() {
    // get command-line arguments
    let args: Vec<String> = env::args().collect();

    if args.len() != 2 {
        eprintln!("Usage: cargo run --bin server <port>");
        std::process::exit(1);
    }

    let port = &args[1];

    println!("Server has been initialized on port {}", port);

    let server = Server::new("server_id".to_string(), port.to_string());
    router.add_server_to_ring(server);


    // server logic goes here...
}