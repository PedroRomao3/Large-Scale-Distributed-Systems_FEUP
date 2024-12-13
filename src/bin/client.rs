use std::io::{self, Write};
use serde_json::json;
use serde_json::Value;
use std::env;
use zmq;

fn main() {//TODO: follow list to incorporate CRDT
    // get command-line arguments
    let args: Vec<String> = env::args().collect();

    if args.len() != 2 {
        eprintln!("Usage: cargo run --bin client <port>");
        std::process::exit(1);
    }

    let host = "localhost"; // Always connects to localhost
    let port = std::env::args().nth(1).expect("Please provide a port as the first argument.");
    let server_address = format!("tcp://{}:{}", host, port);


    let context = zmq::Context::new();
    let socket = context.socket(zmq::REQ).unwrap();
    socket
        .connect(&server_address)
        .expect("Failed to connect to server");

    let mut current_list_id: Option<String> = None;

    loop {
        println!("Choose an action:");
        println!("1: Create New List");
        println!("2: Access List");
        println!("3: Exit");
        print!("Your choice: ");
        io::stdout().flush().unwrap();

        let mut choice = String::new();
        io::stdin().read_line(&mut choice).unwrap();
        let choice = choice.trim();

        match choice {
            "1" => {
                println!("Creating list...");
                let request = json!({
                    "action": "create_list"
                });

                // Send request to the router
                socket
                    .send(request.to_string().as_bytes(), 0)
                    .expect("Failed to send request");


                // Receive the response
                let response = socket.recv_string(0).expect("Failed to receive response");

                println!("Response: {:?}", response);

                let response = response.unwrap_or_else(|_| "Error receiving response".to_string());

                // Parse the JSON response
                match serde_json::from_str::<Value>(&response) {
                    Ok(parsed_response) => {
                        if let Some(status) = parsed_response.get("status") {
                            if status == "success" {
                                if let Some(list_id) = parsed_response.get("unique_list_id") {
                                    println!("List created successfully! ID: {}", list_id);
                                } else {
                                    println!("Error: Missing 'unique_list_id' in response.");
                                }
                            } else {
                                println!(
                                    "Error: {}",
                                    parsed_response
                                        .get("message")
                                        .unwrap_or(&Value::String("Unknown error".to_string()))
                                );
                            }
                        } else {
                            println!("Error: Invalid response format.");
                        }
                    }
                    Err(err) => println!("Failed to parse response: {}", err),
                }
            }
            "2" => {
                print!("Enter list ID to access: ");
                io::stdout().flush().unwrap();
                let mut list_id = String::new();
                io::stdin().read_line(&mut list_id).unwrap();
                let list_id = list_id.trim();

                // Access List Request (Sends to router to fetch list)
                let request = json!({
                    "action": "access_list",
                    "list_id": list_id
                });
                let request_str = request.to_string();
                socket.send(request_str.as_bytes(), 0).expect("Failed to send request");

                let response = socket.recv_string(0).expect("Failed to receive response");
                println!("Response: {}", response.unwrap_or_else(|_| "Error receiving response".to_string()));

                // Set current list ID after successful access
                current_list_id = Some(list_id.to_string());
            }
            "3" => {
                println!("Logging out...");
                break;
            }
            _ => println!("Invalid choice!"),
        }

        if let Some(list_id) = &current_list_id {
            println!("You are managing the list: {}", list_id);
            println!("1: Add Item");
            println!("2: Remove Item");
            println!("3: Remove List");
            println!("4: Go Back");
            print!("Your choice: ");
            io::stdout().flush().unwrap();

            let mut choice = String::new();
            io::stdin().read_line(&mut choice).unwrap();
            let choice = choice.trim();

            match choice {
                "1" => {
                    print!("Enter item name: ");
                    io::stdout().flush().unwrap();
                    let mut item_name = String::new();
                    io::stdin().read_line(&mut item_name).unwrap();
                    let item_name = item_name.trim();

                    //handle quantity of items
                    print!("How many? ");
                    io::stdout().flush().unwrap();
                    let mut quantity = String::new();
                    io::stdin().read_line(&mut quantity).unwrap();
                    let quantity = quantity.trim();
                    //turn into integer
                    let quantity: i32 = quantity.parse().unwrap();


                    // Add Item Request
                    let request = json!({
                        "action": "add_item",
                        "list_id": list_id,
                        "item_name": item_name,
                        "quantity": quantity
                    });
                    let request_str = request.to_string();
                    socket.send(request_str.as_bytes(), 0).expect("Failed to send request");

                    let response = socket.recv_string(0).expect("Failed to receive response");
                    println!("Response: {}", response.unwrap_or_else(|_| "Error receiving response".to_string()));
                }
                "2" => {
                    print!("Enter item name to remove: ");
                    io::stdout().flush().unwrap();
                    let mut item_name = String::new();
                    io::stdin().read_line(&mut item_name).unwrap();
                    let item_name = item_name.trim();

                    // Remove Item Request
                    let request = json!({
                        "action": "remove_item",
                        "list_id": list_id,
                        "item_name": item_name
                    });
                    let request_str = request.to_string();
                    socket.send(request_str.as_bytes(), 0).expect("Failed to send request");

                    let response = socket.recv_string(0).expect("Failed to receive response");
                    println!("Response: {}", response.unwrap_or_else(|_| "Error receiving response".to_string()));
                }
                "3" => {
                    // Remove List Request
                    let request = json!({
                        "action": "remove_list",
                        "list_id": list_id
                    });
                    let request_str = request.to_string();
                    socket.send(request_str.as_bytes(), 0).expect("Failed to send request");

                    let response = socket.recv_string(0).expect("Failed to receive response");
                    println!("Response: {}", response.unwrap_or_else(|_| "Error receiving response".to_string()));
                    current_list_id = None;
                }
                "4" => continue,
                _ => println!("Invalid choice!"),
            }
        }
    }
}
