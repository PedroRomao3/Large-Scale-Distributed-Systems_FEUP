use serde_json::json;
use serde_json::Value;
use shopping_list::ItemStatus;
use shopping_list::NamedShoppingList;
use shopping_list::UserId;
use std::io::{self, Write};
use uuid::Uuid;
use zmq;

const ROUTER_ADDRESS: &str = "tcp://localhost:5555";

struct Client {
    dealer: zmq::Socket,
    user_id: UserId,
    current_list: Option<NamedShoppingList>,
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
            current_list: None,
        })
    }
    fn send_request(&mut self, request: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        self.dealer.send_multipart(&[request], 0)?;
        let response = self.dealer.recv_multipart(0)?;
        Ok(response[0].to_vec())
    }
    fn create_list(&mut self, name: &str) -> Result<(), Box<dyn std::error::Error>> {
        let list = NamedShoppingList::new(name.to_string());
        let request = serde_json::to_vec(&json!({
            "action": "create",
            "list": list,
            "user_id": self.user_id.0.to_string()
        }))?;

        self.send_request(&request)?;
        self.current_list = Some(list);
        Ok(())
    }
    fn add_item(&mut self, name: &str, quantity: u64) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(list) = &mut self.current_list {
            if list.add(name, quantity, self.user_id.clone()) {
                let request = serde_json::to_vec(&json!({
                    "action": "update",
                    "list": list,
                    "user_id": self.user_id.0.to_string()
                }))?;
                self.send_request(&request)?;
            }
        }
        Ok(())
    }
    fn decrease_quantity(
        &mut self,
        name: &str,
        quantity: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(list) = &mut self.current_list {
            if list.decrease_quantity(name, quantity, self.user_id.clone()) {
                let request = serde_json::to_vec(&json!({
                    "action": "update",
                    "list": list,
                    "user_id": self.user_id.0.to_string()
                }))?;
                self.send_request(&request)?;
            }
        }
        Ok(())
    }
    fn remove_item(&mut self, name: &str) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(list) = &mut self.current_list {
            if list.del(name) {
                let request = serde_json::to_vec(&json!({
                    "action": "update",
                    "list": list,
                    "user_id": self.user_id.0.to_string()
                }))?;
                self.send_request(&request)?;
            }
        }
        Ok(())
    }
    fn get_user_input() -> Result<String, io::Error> {
        let mut input = String::new();
        io::stdout().flush()?;
        io::stdin().read_line(&mut input)?;
        Ok(input.trim().to_string())
    }

    fn access_list(&mut self, list_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        let msg_id = Uuid::new_v4().to_string();
        let request = serde_json::to_vec(&json!({
            "msg_id": msg_id,
            "action": "access",
            "list_id": list_id,
            "user_id": self.user_id.0.to_string()
        }))?;

        let parts: Vec<&[u8]> = vec![msg_id.as_bytes(), &request];

        self.dealer.send_multipart(&parts, 0)?;

        // Poll with timeout for response
        let mut items = [self.dealer.as_poll_item(zmq::POLLIN)];
        let timeout = 5000; // 5 seconds

        while zmq::poll(&mut items, timeout).is_ok() {
            if items[0].is_readable() {
                let response = self.dealer.recv_multipart(0)?;
                if response.len() >= 2 {
                    let resp_msg_id = String::from_utf8(response[0].to_vec())?;
                    if resp_msg_id == msg_id {
                        let response_data: Value = serde_json::from_slice(&response[1])?;
                        if let Some(list) = response_data.get("list") {
                            self.current_list = Some(serde_json::from_value(list.clone())?);
                            println!("List accessed successfully!");
                            return Ok(());
                        }
                    }
                }
            }
        }

        Err("Timeout or list not found".into())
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
                    if self.current_list.is_none() {
                        println!("No active list!");
                        continue;
                    }
                    print!("Enter item name: ");
                    let name = Self::get_user_input()?;
                    print!("Enter quantity: ");
                    let qty: u64 = Self::get_user_input()?.parse()?;
                    self.add_item(&name, qty)?;
                }
                "4" => {
                    if self.current_list.is_none() {
                        println!("No active list!");
                        continue;
                    }
                    print!("Enter item name: ");
                    let name = Self::get_user_input()?;
                    self.remove_item(&name)?;
                }
                "5" => {
                    if let Some(list) = &self.current_list {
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
                "6" => {
                    if self.current_list.is_none() {
                        println!("No active list!");
                        continue;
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
