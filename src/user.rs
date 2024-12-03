use serde::{Serialize, Deserialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug)]
pub struct User {
    pub username: String,
    pub unique_id: String,
}

pub struct UserManager {
    pub users: HashMap<String, User>, // Map unique_id to User
}

impl UserManager {
    pub fn new() -> Self {
        UserManager {
            users: HashMap::new(),
        }
    }

    pub fn create_user(&mut self, username: &str) -> User {
        let unique_id = uuid::Uuid::new_v4().to_string();
        let user = User {
            username: username.to_string(),
            unique_id: unique_id.clone(),
        };
        self.users.insert(unique_id.clone(), user.clone());
        user
    }

    pub fn get_user(&self, unique_id: &str) -> Option<&User> {
        self.users.get(unique_id)
    }
}
