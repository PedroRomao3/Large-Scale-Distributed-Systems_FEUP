use std::num::ParseIntError;

// types.rs
use crate::NamedShoppingList;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum Command {
    CreateList { name: String },
    AccessList { list_id: String },
    AddItem { name: String, quantity: u64 },
    RemoveItem { name: String },
    DecreaseQuantity { name: String, quantity: u64 },
    ShowList,
    Exit,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    Create {
        list: NamedShoppingList,
        user_id: String,
    },
    Access {
        list_id: String,
        user_id: String,
    },
    PollAccess {
        list_id: String,
        list: Option<NamedShoppingList>,
    },
    Update {
        list: NamedShoppingList,
        user_id: String,
    },
    Register {
        server_id: String,
        address: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Response {
    pub status: String,
    pub message: Option<String>,
    pub list: Option<NamedShoppingList>,
}

pub type ClientResult<T> = Result<T, ClientError>;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("Network error: {0}")]
    Network(#[from] zmq::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Parse error: {0}")]
    Parse(#[from] ParseIntError),
    #[error("No active list")]
    NoActiveList,
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}
