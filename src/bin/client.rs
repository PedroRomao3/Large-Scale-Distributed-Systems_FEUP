use serde_json::json;
use serde_json::Value;
use shopping_list::ItemStatus;
use shopping_list::NamedShoppingList;
use shopping_list::UserId;
use std::io::{self, Write};
use std::sync::Arc;
use std::sync::Mutex;
use uuid::Uuid;
use zmq;

const ROUTER_ADDRESS: &str = "tcp://localhost:5555";

struct Client {
    dealer: zmq::Socket,
    user_id: UserId,
    current_list: Arc<Mutex<Option<NamedShoppingList>>>,
    polling_thread: Option<std::thread::JoinHandle<()>>,
}

impl Client {
    fn new() -> Result<Self, zmq::Error> {
        let context = zmq::Context::new();
        let dealer = context.socket(zmq::DEALER)?;
        let user_id = UserId(Uuid::new_v4());

        dealer.connect(ROUTER_ADDRESS)?;

        Ok(Client {
            dealer,
            user_id,
            current_list: Arc::new(Mutex::new(None)),
            polling_thread: None,
        })
    }
    fn start_polling(&mut self, list_id: String) {
        let context = zmq::Context::new();
        let socket = context
            .socket(zmq::DEALER)
            .expect("Failed to create polling socket");
        socket
            .connect(ROUTER_ADDRESS)
            .expect("Failed to connect polling socket");

        let shared_list = self.current_list.clone();

        let thread = std::thread::spawn(move || loop {
            let request = json!({
                "action": "access",
                "list_id": list_id,
            });

            if let Ok(request_bytes) = serde_json::to_vec(&request) {
                if let Ok(_) = socket.send_multipart(&[&request_bytes], 0) {
                    if let Ok(response) = socket.recv_multipart(0) {
                        if let Ok(response_data) = serde_json::from_slice::<Value>(&response[1]) {
                            if let Some(list) = response_data.get("list") {
                                if let Ok(updated_list) = serde_json::from_value(list.clone()) {
                                    if let Ok(mut guard) = shared_list.lock() {
                                        *guard = Some(updated_list);
                                        println!("\nList updated!");
                                        println!("\nChoice: ");
                                    }
                                }
                            }
                        }
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        });

        self.polling_thread = Some(thread);
    }
    fn send_request(&mut self, request: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        self.dealer.send_multipart(&[request], 0)?;
        let response = self.dealer.recv_multipart(0)?;
        Ok(response[1].to_vec())
    }

    fn add_item(&mut self, name: &str, quantity: u64) -> Result<(), Box<dyn std::error::Error>> {
        // Prepare request data inside lock scope
        let request = {
            if let Ok(mut guard) = self.current_list.lock() {
                if let Some(list) = &mut *guard {
                    if list.add(name, quantity, self.user_id.clone()) {
                        // Create request while lock is held
                        Some(serde_json::to_vec(&json!({
                            "action": "update",
                            "list": list,
                            "user_id": self.user_id.0.to_string()
                        }))?)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        };

        // Send request after lock is dropped
        if let Some(request) = request {
            self.send_request(&request)?;
        }

        Ok(())
    }

    fn decrease_quantity(
        &mut self,
        name: &str,
        quantity: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let request = {
            if let Ok(mut guard) = self.current_list.lock() {
                if let Some(list) = &mut *guard {
                    if list.decrease_quantity(name, quantity, self.user_id.clone()) {
                        Some(serde_json::to_vec(&json!({
                            "action": "update",
                            "list": list,
                            "user_id": self.user_id.0.to_string()
                        }))?)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(request) = request {
            self.send_request(&request)?;
        }

        Ok(())
    }
    fn remove_item(&mut self, name: &str) -> Result<(), Box<dyn std::error::Error>> {
        // Prepare request data inside lock scope
        let request = {
            if let Ok(mut guard) = self.current_list.lock() {
                if let Some(list) = &mut *guard {
                    if list.del(name) {
                        Some(serde_json::to_vec(&json!({
                            "action": "update",
                            "list": list,
                            "user_id": self.user_id.0.to_string()
                        }))?)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        };

        // Send request after lock is dropped
        if let Some(request) = request {
            self.send_request(&request)?;
        }

        Ok(())
    }
    fn get_user_input() -> Result<String, io::Error> {
        let mut input = String::new();
        io::stdout().flush()?;
        io::stdin().read_line(&mut input)?;
        Ok(input.trim().to_string())
    }
    fn create_list(&mut self, name: &str) -> Result<(), Box<dyn std::error::Error>> {
        let list = NamedShoppingList::new(name.to_string());
        let request = serde_json::to_vec(&json!({
            "action": "create",
            "list": list.clone(),
            "user_id": self.user_id.0.to_string()
        }))?;

        let response = self.send_request(&request)?;
        let response_data = serde_json::from_slice::<Value>(&response)?;
        println!("response_data: {:?}", response_data);

        // Update Arc<Mutex> with new list
        if let Ok(mut guard) = self.current_list.lock() {
            *guard = Some(list);
        }

        Ok(())
    }
    fn access_list(&mut self, list_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        let request = serde_json::to_vec(&json!({
            "action": "access",
            "list_id": list_id,
            "user_id": self.user_id.0.to_string()
        }))?;

        let response = self.send_request(&request)?;
        let response_data = serde_json::from_slice::<Value>(&response)?;

        if response_data["status"] == "success" {
            self.start_polling(list_id.to_string());
        }

        match response_data["status"].as_str() {
            Some("success") => {
                if let Some(list) = response_data.get("list") {
                    // Fix: Update through mutex guard
                    if let Ok(mut guard) = self.current_list.lock() {
                        *guard = Some(serde_json::from_value(list.clone())?);
                    }
                    println!("List accessed successfully!");
                    Ok(())
                } else {
                    println!("Invalid response format");
                    Ok(())
                }
            }
            Some("error") => {
                let msg = response_data["message"].as_str().unwrap_or("Unknown error");
                println!("Error: {}", msg);
                Ok(())
            }
            _ => {
                println!("Unexpected response status");
                Ok(())
            }
        }
    }

    fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        loop {
            println!("\nShopping List Client");
            println!("1. Create new list");
            println!("2. Access existing list"); // New option
            println!("3. Add item");
            println!("4. Remove item");
            println!("5. Show current list");
            println!("6. Decrease quantity");
            println!("7. Exit");
            print!("Choice: ");

            match Self::get_user_input()?.as_str() {
                "1" => {
                    print!("Enter list name: ");
                    let name = Self::get_user_input()?;
                    self.create_list(&name)?;
                }
                "2" => {
                    print!("Enter list ID: ");
                    let list_id = Self::get_user_input()?;
                    self.access_list(&list_id)?;
                }
                "3" => {
                    if let Ok(guard) = self.current_list.lock() {
                        if guard.is_none() {
                            println!("No active list!");
                            continue;
                        }
                    }
                    print!("Enter item name: ");
                    let name = Self::get_user_input()?;
                    print!("Enter quantity: ");
                    let qty: u64 = Self::get_user_input()?.parse()?;
                    self.add_item(&name, qty)?;
                }
                "4" => {
                    if let Ok(guard) = self.current_list.lock() {
                        if guard.is_none() {
                            println!("No active list!");
                            continue;
                        }
                    }
                    print!("Enter item name: ");
                    let name = Self::get_user_input()?;
                    self.remove_item(&name)?;
                }
                "5" => {
                    if let Ok(guard) = self.current_list.lock() {
                        if let Some(list) = &*guard {
                            println!("\nCurrent List:");
                            for (name, status) in list.items() {
                                match status {
                                    ItemStatus::Available(qty) => println!("- {} ({})", name, qty),
                                    ItemStatus::Bought => println!("- {} (bought)", name),
                                    ItemStatus::BoughtForever => println!("- {} (removed)", name),
                                }
                            }
                        } else {
                            println!("No active list!");
                        }
                    }
                }
                "6" => {
                    if let Ok(guard) = self.current_list.lock() {
                        if guard.is_none() {
                            println!("No active list!");
                            continue;
                        }
                    }
                    print!("Enter item name: ");
                    let name = Self::get_user_input()?;
                    print!("Enter quantity to decrease: ");
                    let qty: u64 = Self::get_user_input()?.parse()?;
                    self.decrease_quantity(&name, qty)?;
                }
                "7" => break,
                _ => println!("Invalid choice"),
            }
        }
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = Client::new()?;
    client.run()?;
    Ok(())
}
