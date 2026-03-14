// ui.rs
use crate::commands::CommandProcessor;
use crate::types::{ClientError, ClientResult, Command};
use std::io::{self, Write};
pub struct ClientUI {
    processor: CommandProcessor,
}

impl ClientUI {
    pub fn new(processor: CommandProcessor) -> Self {
        Self { processor }
    }

    pub fn run(&mut self) -> ClientResult<()> {
        loop {
            self.display_menu()?;
            let command = self.get_command()?;

            match command {
                Command::Exit => break,
                cmd => {
                    if let Err(e) = self.processor.execute(cmd) {
                        println!("Error: {}", e);
                    }
                }
            }
        }
        Ok(())
    }

    fn display_menu(&mut self) -> ClientResult<()> {
        println!("\nShopping List Client");
        println!("1. Create new list");
        println!("2. Access existing list");
        println!("3. Add item");
        println!("4. Remove item");
        println!("5. Show current list");
        println!("6. Decrease quantity");
        println!("7. Exit");
        print!("Choice: ");
        io::stdout().flush()?;
        Ok(())
    }

    fn get_command(&self) -> ClientResult<Command> {
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;

        match input.trim() {
            "1" => {
                print!("Enter list name: ");
                io::stdout().flush()?;
                let name = self.get_input()?;
                Ok(Command::CreateList { name })
            }
            "2" => {
                print!("Enter list ID: ");
                io::stdout().flush()?;
                let list_id = self.get_input()?;
                Ok(Command::AccessList { list_id })
            }
            "3" => {
                print!("Enter item name: ");
                io::stdout().flush()?;
                let name = self.get_input()?;
                print!("Enter quantity: ");
                io::stdout().flush()?;
                let quantity = self.get_input()?.parse()?;
                Ok(Command::AddItem { name, quantity })
            }
            "4" => {
                print!("Enter item name: ");
                io::stdout().flush()?;
                let name = self.get_input()?;
                Ok(Command::RemoveItem { name })
            }
            "5" => Ok(Command::ShowList),
            "6" => {
                print!("Enter item name: ");
                io::stdout().flush()?;
                let name = self.get_input()?;
                print!("Enter quantity to decrease: ");
                io::stdout().flush()?;
                let quantity = self.get_input()?.parse()?;
                Ok(Command::DecreaseQuantity { name, quantity })
            }
            "7" => Ok(Command::Exit),
            _ => Err(ClientError::InvalidInput("Invalid choice".into())),
        }
    }

    fn get_input(&self) -> ClientResult<String> {
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        Ok(input.trim().to_string())
    }
}
