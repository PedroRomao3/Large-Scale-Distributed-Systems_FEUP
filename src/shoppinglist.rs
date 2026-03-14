use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::File;
use std::io::{BufReader, BufWriter, Error, Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ListId(pub Uuid);

impl fmt::Display for ListId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UserId(pub Uuid);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PNCounter {
    positive: HashMap<UserId, u64>,
    negative: HashMap<UserId, u64>,
}

impl PNCounter {
    fn new() -> Self {
        PNCounter {
            positive: HashMap::new(),
            negative: HashMap::new(),
        }
    }

    fn increment(&mut self, source_id: UserId, value: u64) {
        *self.positive.entry(source_id).or_insert(0) += value;
    }

    fn decrement(&mut self, source_id: UserId, value: u64) {
        *self.negative.entry(source_id).or_insert(0) += value;
    }

    fn value(&self) -> i64 {
        let positive: u64 = self.positive.values().sum();
        let negative: u64 = self.negative.values().sum();
        positive as i64 - negative as i64
    }

    fn merge(&mut self, other: &PNCounter) {
        for (source, &count) in &other.positive {
            let current = *self.positive.get(source).unwrap_or(&0);
            self.positive.insert(source.clone(), current.max(count));
        }

        for (source, &count) in &other.negative {
            let current = *self.negative.get(source).unwrap_or(&0);
            self.negative.insert(source.clone(), current.max(count));
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ShoppingListItem {
    name: String,
    pn_counter: PNCounter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedShoppingList {
    list_id: ListId,
    name: String,
    items_counters: HashMap<String, ShoppingListItem>,
    /// Tombstone set
    removed: HashSet<String>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub enum ItemStatus {
    Available(i64), // Quantity available
    Bought,         // Quantity was decremented to 0
    BoughtForever,  // está no tombstone
}

pub trait ReadWriteShoppingList: Sized {
    fn from_reader(read: impl Read) -> Result<Self, Error>;
    fn to_writer(&self, write: impl Write) -> Result<(), Error>;
    fn merge(&mut self, other: &Self);
}

impl ReadWriteShoppingList for NamedShoppingList {
    fn from_reader(read: impl Read) -> Result<Self, Error> {
        let list = serde_json::from_reader(read)?;
        Ok(list)
    }

    fn to_writer(&self, write: impl Write) -> Result<(), Error> {
        serde_json::to_writer(write, &self)?;
        Ok(())
    }

    fn merge(&mut self, other: &Self) {
        for (name, other_item) in &other.items_counters {
            if self.removed.contains(name) {
                continue;
            }

            let item = self
                .items_counters
                .entry(name.clone())
                .or_insert(ShoppingListItem {
                    name: name.clone(),
                    pn_counter: PNCounter::new(),
                });
            item.pn_counter.merge(&other_item.pn_counter);
        }

        self.removed.extend(other.removed.iter().cloned());
    }
}

pub struct FileBackedShoppingList<T: ReadWriteShoppingList> {
    shopping_list: T,
    filename: PathBuf,
}

impl<T: ReadWriteShoppingList> FileBackedShoppingList<T> {
    pub fn new(shopping_list: T, filename: PathBuf) -> Self {
        FileBackedShoppingList {
            shopping_list,
            filename,
        }
    }

    pub fn load(filename: &Path) -> Result<Self, Error> {
        let file = File::open(filename)?;
        let reader = BufReader::new(file);
        let shopping_list = T::from_reader(reader)?;
        Ok(Self {
            shopping_list,
            filename: filename.to_path_buf(),
        })
    }

    pub fn save(&self) -> Result<(), Error> {
        let temp_filename = self.filename.with_extension("tmp");
        let temp_file = File::create(&temp_filename)?;
        let writer = BufWriter::new(temp_file);

        self.shopping_list.to_writer(writer)?;
        std::fs::rename(temp_filename, &self.filename)?;

        Ok(())
    }

    pub fn get_list(&self) -> &T {
        &self.shopping_list
    }

    pub fn get_list_mut(&mut self) -> &mut T {
        &mut self.shopping_list
    }

    pub fn merge_and_save(&mut self, other: &Self) -> Result<(), Error> {
        self.shopping_list.merge(&other.shopping_list);
        self.save()
    }
}

impl NamedShoppingList {
    pub fn new(name: String) -> Self {
        NamedShoppingList {
            list_id: ListId(Uuid::new_v4()),
            name,
            items_counters: HashMap::new(),
            removed: HashSet::new(),
        }
    }

    pub fn get_id(&self) -> &ListId {
        &self.list_id
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn add(&mut self, item_name: &str, quantity: u64, user_id: UserId) -> bool {
        if self.removed.contains(item_name) {
            return false;
        }

        let item = self
            .items_counters
            .entry(item_name.to_string())
            .or_insert(ShoppingListItem {
                name: item_name.to_string(),
                pn_counter: PNCounter::new(),
            });

        item.pn_counter.increment(user_id, quantity);
        true
    }

    pub fn decrease_quantity(&mut self, item_name: &str, quantity: u64, user_id: UserId) -> bool {
        if self.removed.contains(item_name) || !self.items_counters.contains_key(item_name) {
            return false;
        }

        let item = self.items_counters.get_mut(item_name).unwrap();
        item.pn_counter.decrement(user_id, quantity);
        true
    }

    pub fn del(&mut self, item_name: &str) -> bool {
        if !self.items_counters.contains_key(item_name) {
            return false;
        }
        self.removed.insert(item_name.to_string());
        true
    }

    pub fn merge(&mut self, other: &Self) {
        if self.list_id != other.list_id {
            return;
        }
        for (name, other_item) in &other.items_counters {
            if self.removed.contains(name) {
                continue;
            }

            let item = self
                .items_counters
                .entry(name.clone())
                .or_insert(ShoppingListItem {
                    name: name.clone(),
                    pn_counter: PNCounter::new(),
                });
            item.pn_counter.merge(&other_item.pn_counter);
        }

        self.removed.extend(other.removed.iter().cloned());
    }

    pub fn items(&self) -> Vec<(&str, ItemStatus)> {
        self.items_counters
            .iter()
            .map(|(name, item)| {
                let status = if self.removed.contains(name) {
                    ItemStatus::BoughtForever
                } else {
                    let quantity = item.pn_counter.value();
                    if quantity > 0 {
                        ItemStatus::Available(quantity)
                    } else {
                        ItemStatus::Bought
                    }
                };
                (name.as_str(), status)
            })
            .filter(|(_, status)| {
                matches!(
                    status,
                    ItemStatus::Available(_) | ItemStatus::BoughtForever | ItemStatus::Bought
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decrease_quantity() {
        let mut list = NamedShoppingList::new("test".into());
        let user_id = UserId(Uuid::new_v4());

        list.add("Apples", 10, user_id.clone());

        assert!(list.decrease_quantity("Apples", 3, user_id.clone()));

        let items = list.items();
        assert_eq!(items[0], ("Apples", ItemStatus::Available(7)));

        assert!(!list.decrease_quantity("Bananas", 1, user_id));
    }
    #[test]
    fn test_unique_items() {
        let mut list_1 = NamedShoppingList::new(String::from("list_1"));
        let mut list_2 = NamedShoppingList::new(String::from("list_2"));

        list_1.add("Bananas", 5, UserId(Uuid::new_v4()));
        list_2.add("Bananas", 3, UserId(Uuid::new_v4()));

        list_1.merge(&list_2);
        {
            let bana_items: Vec<_> = list_1
                .items()
                .into_iter()
                .filter(|(name, _)| *name == "Bananas")
                .collect();
            assert_eq!(bana_items.len(), 1);

            let (_, status) = &bana_items[0];
            assert_eq!(status, &ItemStatus::Available(8));
        }
        list_2.del("Bananas");
        list_1.merge(&list_2);

        let bana_items: Vec<_> = list_1
            .items()
            .into_iter()
            .filter(|(name, _)| *name == "Bananas")
            .collect();
        let (_, status) = &bana_items[0];
        assert_eq!(bana_items.len(), 1);
        assert_eq!(status, &ItemStatus::BoughtForever);
    }

    //TODO:implement read/write trait for list
    //pelos testes crdt aparenta funciopnar
    #[test]
    fn test_tombstone_behavior() {
        let mut list_1 = NamedShoppingList::new(String::from("list_1"));
        let mut list_2 = NamedShoppingList::new(String::from("list_2"));

        list_1.add("Apples", 5, UserId(Uuid::new_v4()));
        list_1.del("Apples");
        list_2.add("Apples", 3, UserId(Uuid::new_v4()));

        list_1.merge(&list_2);

        let items = list_1.items();
        let apple_status = items
            .iter()
            .find(|(name, _)| *name == "Apples")
            .map(|(_, status)| status);

        assert_eq!(apple_status, Some(&ItemStatus::BoughtForever));
    }

    #[test]
    fn test_merge_different_source_counts() {
        let mut list_1 = NamedShoppingList::new(String::from("list_1"));
        let mut list_2 = NamedShoppingList::new(String::from("list_2"));
        let source1 = UserId(Uuid::new_v4());
        let source2 = UserId(Uuid::new_v4());
        let source3 = UserId(Uuid::new_v4());

        list_1.add("Bananas", 5, source1.clone());
        list_1.add("Bananas", 3, source2.clone());
        list_2.add("Bananas", 2, source3.clone());

        list_1.merge(&list_2);

        let bananas_status = list_1
            .items()
            .into_iter()
            .find(|(name, _)| *name == "Bananas")
            .map(|(_, status)| status);

        assert_eq!(bananas_status, Some(ItemStatus::Available(10)));
    }

    #[test]
    fn test_crdt_with_decrements() {
        let mut list_1 = NamedShoppingList::new(String::from("list_1"));
        let mut list_2 = NamedShoppingList::new(String::from("list_2"));
        let source1 = UserId(Uuid::new_v4());
        let source2 = UserId(Uuid::new_v4());
        let source3 = UserId(Uuid::new_v4());

        list_1.add("Apples", 10, source1.clone());
        list_1.add("Bananas", 8, source1.clone());

        let item = list_1.items_counters.get_mut("Apples").unwrap();
        item.pn_counter.decrement(source2.clone(), 3);

        list_2.add("Apples", 5, source3.clone());
        list_2.add("Bananas", 2, source2.clone());

        let item = list_2.items_counters.get_mut("Apples").unwrap();
        item.pn_counter.decrement(source2.clone(), 2);

        let item = list_2.items_counters.get_mut("Bananas").unwrap();
        item.pn_counter.decrement(source3.clone(), 10);

        list_1.merge(&list_2);

        let items: HashMap<_, _> = list_1.items().into_iter().collect();

        assert_eq!(items.get("Apples"), Some(&ItemStatus::Available(12)));
        assert_eq!(items.get("Bananas"), Some(&ItemStatus::Bought));
    }

    #[test]

    fn test_item_status_serde() {
        let status = ItemStatus::Available(42);
        let serialized = serde_json::to_string(&status).unwrap();
        let deserialized: ItemStatus = serde_json::from_str(&serialized).unwrap();
        assert_eq!(status, deserialized);

        let status = ItemStatus::Bought;
        let serialized = serde_json::to_string(&status).unwrap();
        let deserialized: ItemStatus = serde_json::from_str(&serialized).unwrap();
        assert_eq!(status, deserialized);

        let status = ItemStatus::BoughtForever;
        let serialized = serde_json::to_string(&status).unwrap();
        let deserialized: ItemStatus = serde_json::from_str(&serialized).unwrap();
        assert_eq!(status, deserialized);
    }
    #[test]
    fn test_list_serde() {
        let mut list = NamedShoppingList::new("Test List".into());
        let user1 = UserId(Uuid::new_v4());
        let user2 = UserId(Uuid::new_v4());

        list.add("Apples", 5, user1.clone());
        list.add("Bananas", 3, user2.clone());
        list.decrease_quantity("Bananas", 3, user1.clone());
        list.add("Oranges", 1, user1.clone());
        list.del("Oranges");

        let serialized = serde_json::to_string(&list).unwrap();
        let deserialized: NamedShoppingList = serde_json::from_str(&serialized).unwrap();

        // Rest of assertions remain same
        let original_items: HashMap<_, _> = list.items().into_iter().collect();
        let deserialized_items: HashMap<_, _> = deserialized.items().into_iter().collect();
        assert_eq!(original_items, deserialized_items);

        assert_eq!(
            original_items.get("Apples"),
            Some(&ItemStatus::Available(5))
        );
        assert_eq!(original_items.get("Bananas"), Some(&ItemStatus::Bought));
        assert_eq!(
            original_items.get("Oranges"),
            Some(&ItemStatus::BoughtForever)
        );
    }
}
