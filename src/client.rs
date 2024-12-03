use std::io::{self, Write};
use serde_json::json;
use zmq;

fn main() {
    let context = zmq::Context::new();
    let socket = context.socket(zmq::REQ).unwrap();
    socket.connect("tcp://localhost:5555").expect("Failed to connect to router");

    let mut logged_in = false;
    let mut user_id: Option<String> = None;
    let mut current_list_id: Option<String> = None;

    loop {
        if !logged_in {
            println!("Choose an action:");
            println!("1: Create Account");
            println!("2: Login");
            println!("3: Exit");
            print!("Your choice: ");
            io::stdout().flush().unwrap();

            let mut choice = String::new();
            io::stdin().read_line(&mut choice).unwrap();
            let choice = choice.trim();

            match choice {
                "1" => {
                    print!("Enter username: ");
                    io::stdout().flush().unwrap();
                    let mut username = String::new();
                    io::stdin().read_line(&mut username).unwrap();
                    let username = username.trim();

                    // Create Account (Sends to router to handle user creation)
                    let request = json!({
                        "action": "create_account",
                        "username": username
                    });
                    let request_str = request.to_string();
                    println!("Request to send: {}", request_str);
                    socket.send(request_str.as_bytes(), 0).expect("Failed to send request");
                    println!("Sent message: {}", request_str);  // After sending

                    let response = socket.recv_string(0).expect("Failed to receive response");
                    println!("Response: {}", response.unwrap_or_else(|_| "Error receiving response".to_string()));

                    // Log the user in after account creation
                    logged_in = true;
                    user_id = Some(username.to_string());
                }
                "2" => {
                    print!("Enter username: ");
                    io::stdout().flush().unwrap();
                    let mut username = String::new();
                    io::stdin().read_line(&mut username).unwrap();
                    let username = username.trim();

                    print!("Enter unique user ID: ");
                    io::stdout().flush().unwrap();
                    let mut unique_id = String::new();
                    io::stdin().read_line(&mut unique_id).unwrap();
                    let unique_id = unique_id.trim();

                    // Login Request (Sends login data to router)
                    let request = json!({
                        "action": "login",
                        "username": username,
                        "unique_id": unique_id
                    });
                    let request_str = request.to_string();
                    socket.send(request_str.as_bytes(), 0).expect("Failed to send request");

                    let response = socket.recv_string(0).expect("Failed to receive response");
                    println!("Response: {}", response.unwrap_or_else(|_| "Error receiving response".to_string()));

                    logged_in = true;
                    user_id = Some(unique_id.to_string());
                }
                "3" => break, // Exit the application
                _ => println!("Invalid choice!"),
            }
        } else {
            println!("Welcome! Choose an action:");
            println!("1: Create New List");
            println!("2: Access List");
            println!("3: Logout");
            print!("Your choice: ");
            io::stdout().flush().unwrap();

            let mut choice = String::new();
            io::stdin().read_line(&mut choice).unwrap();
            let choice = choice.trim();

            match choice {
                "1" => {
                    print!("Enter list name: ");
                    io::stdout().flush().unwrap();
                    let mut list_name = String::new();
                    io::stdin().read_line(&mut list_name).unwrap();
                    let list_name = list_name.trim();

                    // Create List (Sends to router to handle list creation)
                    let request = json!({
                        "action": "create_list",
                        "list_name": list_name,
                        "user_id": user_id.as_ref().unwrap()
                    });
                    let request_str = request.to_string();
                    socket.send(request_str.as_bytes(), 0).expect("Failed to send request");

                    let response = socket.recv_string(0).expect("Failed to receive response");
                    println!("Response: {}", response.unwrap_or_else(|_| "Error receiving response".to_string()));

                    // After creation, access the new list automatically
                    current_list_id = Some(list_name.to_string());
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
                    logged_in = false;
                    user_id = None;
                    current_list_id = None;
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

                        // Add Item Request
                        let request = json!({
                            "action": "add_item",
                            "list_id": list_id,
                            "item_name": item_name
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

                        // Logout after removing the list
                        logged_in = false;
                        user_id = None;
                        current_list_id = None;
                    }
                    "4" => continue,
                    _ => println!("Invalid choice!"),
                }
            }
        }
    }
}
