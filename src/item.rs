#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub unique_id: String,
}

pub fn create_item(name: &str) -> Item {
    let unique_id = uuid::Uuid::new_v4().to_string();
    Item {
        name: name.to_string(),
        unique_id,
    }
}
