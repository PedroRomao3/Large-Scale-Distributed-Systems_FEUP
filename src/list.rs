use serde::{Serialize, Deserialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ShoppingItem {
    pub name: String,
    pub quantity: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ShoppingList {
    pub unique_id: String,
    pub items: Vec<ShoppingItem>, // Items with name and quantity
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

    /// Creates a new shopping list and adds it to the manager
    pub fn create_list(&mut self, unique_id: &str, items: Vec<(String, u32)>) -> ShoppingList {
        let shopping_items: Vec<ShoppingItem> = items
            .into_iter()
            .map(|(name, quantity)| ShoppingItem { name, quantity })
            .collect();

        let list = ShoppingList {
            unique_id: unique_id.to_string(),
            items: shopping_items,
        };

        self.lists.insert(unique_id.to_string(), list.clone());
        list
    }

    /// Fetches a shopping list by its unique ID
    pub fn get_list(&self, unique_id: &str) -> Option<&ShoppingList> {
        self.lists.get(unique_id)
    }
}
