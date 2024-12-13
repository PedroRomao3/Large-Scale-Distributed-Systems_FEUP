use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceId(pub Uuid);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PNCounter {
    positive: HashMap<SourceId, u64>,
    negative: HashMap<SourceId, u64>,
}

impl PNCounter {
    /// Create a new empty PN Counter
    fn new() -> Self {
        PNCounter {
            positive: HashMap::new(),
            negative: HashMap::new(),
        }
    }

    fn increment(&mut self, source_id: SourceId, value: u64) {
        *self.positive.entry(source_id).or_insert(0) += value;
    }

    fn decrement(&mut self, source_id: SourceId, value: u64) {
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

/// The Convergent Replicated Shopping List
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedShoppingList {//TODO: add uuid and name
    source_id: SourceId,
    added: HashMap<String, ShoppingListItem>,
    /// Tombstone set
    removed: HashSet<String>,
}

#[derive(Debug, PartialEq)]
pub enum ItemStatus {
    Available(i64), // Quantity available
    Bought,         // Quantity was decremented to 0
    BoughtForever,  // Item was removed, inserted in the tombstone set
}

impl NamedShoppingList {
    pub fn new() -> Self {
        NamedShoppingList {
            source_id: SourceId(Uuid::new_v4()),
            added: HashMap::new(),
            removed: HashSet::new(),
        }
    }

    pub fn add(&mut self, item_name: &str, quantity: u64) -> bool {
        // Check if the item is in the removed set
        if self.removed.contains(item_name) {
            return false;
        }

        let item = self
            .added
            .entry(item_name.to_string())
            .or_insert(ShoppingListItem {
                name: item_name.to_string(),
                pn_counter: PNCounter::new(),
            });

        item.pn_counter.increment(self.source_id.clone(), quantity);//TODO: fix src id(should be user id)
        true
    }

    pub fn add_from_source(&mut self, item_name: &str, quantity: u64, source_id: SourceId) -> bool {
        // Check if the item is in the removed set
        if self.removed.contains(item_name) {
            return false;
        }

        let item = self
            .added
            .entry(item_name.to_string())
            .or_insert(ShoppingListItem {
                name: item_name.to_string(),
                pn_counter: PNCounter::new(),
            });

        item.pn_counter.increment(source_id, quantity);
        true
    }

    pub fn del(&mut self, item_name: &str) -> bool {
        // First check if item exists in added or was already removed
        let exists = self.added.contains_key(item_name) || self.removed.contains(item_name);
        // Then add to tombstone set
        self.removed.insert(item_name.to_string());
        exists
    }

    pub fn merge(&mut self, other: &Self) {
        for (name, other_item) in &other.added {
            // Skip if the item is in the local removed set
            if self.removed.contains(name) {
                continue;
            }

            // Get or create the item, merging quantities
            let item = self.added.entry(name.clone()).or_insert(ShoppingListItem {
                name: name.clone(),
                pn_counter: PNCounter::new(),
            });
            item.pn_counter.merge(&other_item.pn_counter);
        }

        self.removed.extend(other.removed.iter().cloned()); //cloned is not the only option her
    }

    pub fn items(&self) -> Vec<(&str, ItemStatus)> {//check
        self.added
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
            .filter(|(_, status)| matches!(status, ItemStatus::Available(_) | ItemStatus::BoughtForever | ItemStatus::Bought))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unique_items() {
        let mut list_1 = NamedShoppingList::new();
        let mut list_2 = NamedShoppingList::new();

        list_1.add("Bananas", 5);
        list_2.add("Bananas", 3);

        list_1.merge(&list_2);
        {
            let bana_items: Vec<_> = list_1
                .items()
                .into_iter() // Use into_iter() instead of iter()
                .filter(|(name, _)| *name == "Bananas")
                .collect();
            assert_eq!(bana_items.len(), 1);

            let (_, status) = &bana_items[0]; // Reference the tuple
            assert_eq!(status, &ItemStatus::Available(8));
        }
        list_2.del("Bananas");
        list_1.merge(&list_2);

        let bana_items: Vec<_> = list_1
            .items()
            .into_iter() // Use into_iter() instead of iter()
            .filter(|(name, _)| *name == "Bananas")
            .collect();
        let (_, status) = &bana_items[0];
        assert_eq!(bana_items.len(), 1);
        assert_eq!(status, &ItemStatus::BoughtForever);
    }

    //TODO:implement read/write trait for list

    #[test]
    fn test_tombstone_behavior() {
        let mut list_1 = NamedShoppingList::new();
        let mut list_2 = NamedShoppingList::new();

        list_1.add("Apples", 5);
        list_1.del("Apples");
        list_2.add("Apples", 3);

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
        let mut list_1 = NamedShoppingList::new();
        let mut list_2 = NamedShoppingList::new();
        let source1 = SourceId(Uuid::new_v4());
        let source2 = SourceId(Uuid::new_v4());
        let source3 = SourceId(Uuid::new_v4());

        list_1.add_from_source("Bananas", 5, source1.clone());
        list_1.add_from_source("Bananas", 3, source2.clone());
        list_2.add_from_source("Bananas", 2, source3.clone());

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
        let mut list_1 = NamedShoppingList::new();
        let mut list_2 = NamedShoppingList::new();
        let source1 = SourceId(Uuid::new_v4());
        let source2 = SourceId(Uuid::new_v4());
        let source3 = SourceId(Uuid::new_v4());

        list_1.add_from_source("Apples", 10, source1.clone());
        list_1.add_from_source("Bananas", 8, source1.clone());

        let item = list_1.added.get_mut("Apples").unwrap();
        item.pn_counter.decrement(source2.clone(), 3);

        list_2.add_from_source("Apples", 5, source3.clone());
        list_2.add_from_source("Bananas", 2, source2.clone());

        let item = list_2.added.get_mut("Apples").unwrap();
        item.pn_counter.decrement(source2.clone(), 2);

        let item = list_2.added.get_mut("Bananas").unwrap();
        item.pn_counter.decrement(source3.clone(), 10);

        list_1.merge(&list_2);

        let items: HashMap<_, _> = list_1.items().into_iter().collect();

        assert_eq!(items.get("Apples"), Some(&ItemStatus::Available(12)));
        assert_eq!(items.get("Bananas"), Some(&ItemStatus::Bought));
    }
}
