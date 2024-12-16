// commands.rs
use crate::network::NetworkClient;
use crate::state::ClientState;
use crate::types::{ClientResult, Command, Request, Response};
use crate::{ItemStatus, NamedShoppingList, UserId};
use std::thread;
use std::time::Duration;
pub struct CommandProcessor {
    network: NetworkClient,
    state: ClientState,
    user_id: UserId,
}

impl CommandProcessor {
    pub fn new(network: NetworkClient, user_id: UserId) -> Self {
        Self {
            network,
            state: ClientState::new(),
            user_id,
        }
    }

    pub fn execute(&mut self, command: Command) -> ClientResult<()> {
        match command {
            Command::CreateList { name } => self.create_list(name),
            Command::AccessList { list_id } => self.access_list(list_id),
            Command::AddItem { name, quantity } => self.add_item(name, quantity),
            Command::RemoveItem { name } => self.remove_item(name),
            Command::DecreaseQuantity { name, quantity } => self.decrease_quantity(name, quantity),
            Command::ShowList => self.show_list(),
            Command::Exit => Ok(()),
        }
    }

    fn create_list(&mut self, name: String) -> ClientResult<()> {
        let list = NamedShoppingList::new(name);
        let list_id = list.get_id().0.to_string();
        println!("Creating list {}", list_id);
        let request = Request::Create {
            list: list.clone(),
            user_id: self.user_id.0.to_string(),
        };
        self.state.update_list(list)?;
        let response = self.network.send_request(&request)?;
        if response.status == "success" {
            self.start_polling(list_id)?;
        }
        Ok(())
    }
    fn access_list(&mut self, list_id: String) -> ClientResult<()> {
        println!("Accessing list {}", list_id);
        let request = Request::Access {
            list_id: list_id.clone(),
            user_id: self.user_id.0.to_string(),
        };

        let response = self.network.send_request(&request)?;
        println!("Response: {:?}", response);
        if response.status == "success" {
            if let Some(list) = response.list {
                self.state.update_list(list)?;
                self.start_polling(list_id)?;
            }
        }
        Ok(())
    }

    fn add_item(&mut self, name: String, quantity: u64) -> ClientResult<()> {
        let request = {
            match self.state.get_list()? {
                Some(mut list) => {
                    if list.add(&name, quantity, self.user_id.clone()) {
                        Some(Request::Update {
                            list: list.clone(),
                            user_id: self.user_id.0.to_string(),
                        })
                    } else {
                        None
                    }
                }
                None => None,
            }
        };

        if let Some(req) = request {
            self.network.send_request(&req)?;
        }
        Ok(())
    }

    fn remove_item(&mut self, name: String) -> ClientResult<()> {
        let request = {
            match self.state.get_list()? {
                // First unwrap Result with ?
                Some(mut list) => {
                    // Then handle Option
                    if list.del(&name) {
                        Some(Request::Update {
                            list: list.clone(),
                            user_id: self.user_id.0.to_string(),
                        })
                    } else {
                        None
                    }
                }
                None => None,
            }
        };

        if let Some(req) = request {
            self.network.send_request(&req)?;
        }
        Ok(())
    }

    fn decrease_quantity(&mut self, name: String, quantity: u64) -> ClientResult<()> {
        let request = {
            match self.state.get_list()? {
                // Unwrap Result
                Some(mut list) => {
                    // Handle Option
                    if list.decrease_quantity(&name, quantity, self.user_id.clone()) {
                        Some(Request::Update {
                            list: list.clone(),
                            user_id: self.user_id.0.to_string(),
                        })
                    } else {
                        None
                    }
                }
                None => None,
            }
        };

        if let Some(req) = request {
            self.network.send_request(&req)?;
        }
        Ok(())
    }

    fn show_list(&self) -> ClientResult<()> {
        match self.state.get_list()? {
            // Unwrap Result
            Some(list) => {
                // Handle Option
                println!("\nCurrent List:");
                for (name, status) in list.items() {
                    match status {
                        ItemStatus::Available(qty) => println!("- {} ({})", name, qty),
                        ItemStatus::Bought => println!("- {} (bought)", name),
                        ItemStatus::BoughtForever => println!("- {} (removed)", name),
                    }
                }
            }
            None => println!("No active list"),
        }
        Ok(())
    }
    fn start_polling(&mut self, list_id: String) -> ClientResult<()> {
        let socket = self.network.create_polling_socket()?;
        let state = self.state.clone();

        // Set receive timeout to avoid blocking forever
        socket.set_rcvtimeo(1000)?; // 1 second timeout

        let thread = thread::spawn(move || loop {
            // Clear any pending messages first
            while let Ok(_) = socket.recv_multipart(zmq::DONTWAIT) {
                // Drain old messages
            }

            let request = Request::PollAccess {
                list_id: list_id.clone(),
                list: state.get_list().ok().flatten(),
            };

            if let Ok(request_bytes) = serde_json::to_vec(&request) {
                match socket.send_multipart(&[&request_bytes], 0) {
                    Ok(_) => {
                        // Use poll to check for response with timeout
                        let mut items = [socket.as_poll_item(zmq::POLLIN)];
                        match zmq::poll(&mut items, 1000) {
                            Ok(n) if n > 0 && items[0].is_readable() => {
                                // Blocking receive since we know there's data
                                if let Ok(response) = socket.recv_multipart(0) {
                                    if response.len() > 1 {
                                        if let Ok(response_data) =
                                            serde_json::from_slice::<Response>(&response[1])
                                        {
                                            if let Some(list) = response_data.list {
                                                state.update_list(list).ok();
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {} // Timeout or error, continue polling
                        }
                    }
                    Err(e) => println!("Failed to send poll request: {}", e),
                }
            }

            thread::sleep(Duration::from_secs(1));
        });

        self.state.set_polling_thread(thread);
        Ok(())
    }
}
