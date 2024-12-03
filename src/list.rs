use serde::{Serialize, Deserialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug)]
pub struct ShoppingList {
    pub name: String,
    pub unique_id: String,
    pub user_id: String,
    pub items: Vec<String>, // Item names
}

pub struct ListManager {
    pub lists: HashMap<String, ShoppingList>, // Map unique_id to ShoppingList
}

impl ListManager {
    pub fn new() -> Self {
        ListManager {
            lists: HashMap::new(),
        }
    }

    pub fn create_list(&mut self, name: &str, user_id: &str) -> ShoppingList {
        let unique_id = uuid::Uuid::new_v4().to_string();
        let list = ShoppingList {
            name: name.to_string(),
            unique_id: unique_id.clone(),
            user_id: user_id.to_string(),
            items: vec![],
        };
        self.lists.insert(unique_id.clone(), list.clone());
        list
    }

    pub fn get_list(&self, unique_id: &str) -> Option<&ShoppingList> {
        self.lists.get(unique_id)
    }
}
