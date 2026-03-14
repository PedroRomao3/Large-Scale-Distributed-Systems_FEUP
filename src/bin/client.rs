// src/bin/client.rs

use shopping_list::commands::CommandProcessor;
use shopping_list::network::NetworkClient;
use shopping_list::types::ClientResult;
use shopping_list::ui::ClientUI;
use shopping_list::UserId;
use uuid::Uuid;

const ROUTER_ADDRESS: &str = "tcp://localhost:5555";

fn main() -> ClientResult<()> {
    let network = NetworkClient::new(ROUTER_ADDRESS)?;
    let user_id = UserId(Uuid::new_v4());
    let processor = CommandProcessor::new(network, user_id);
    let mut ui = ClientUI::new(processor);
    ui.run()
}
