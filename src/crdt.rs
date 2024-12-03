use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

type Timestamp = u64;

#[derive(Debug, Clone)]
struct LWWElement<V> {
    value: V,
    timestamp: Timestamp,
}

impl<V> LWWElement<V> {
    fn new(value: V, timestamp: Timestamp) -> Self {
        Self { value, timestamp }
    }
}

#[derive(Debug, Clone)]
struct LWWMap<K, V> {
    entries: HashMap<K, LWWElement<V>>,
}

impl<K: Eq + std::hash::Hash, V> LWWMap<K, V> {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    fn insert(&mut self, key: K, value: V, timestamp: Timestamp) {
        match self.entries.get(&key) {
            Some(existing) if existing.timestamp > timestamp => {
                return;
            }
            _ => {
                self.entries.insert(key, LWWElement::new(value, timestamp));
            }
        }
    }

    fn remove(&mut self, key: K, timestamp: Timestamp) {
        self.insert(key, None, timestamp);
    }

    fn merge(&mut self, other: &Self) {
        for (key, other_entry) in &other.entries {
            self.insert(
                key.clone(),
                other_entry.value.clone(),
                other_entry.timestamp,
            );
        }
    }

    fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|e| &e.value)
    }
}

fn current_timestamp() -> Timestamp {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Time went backwards")
        .as_secs()
}

fn main() {
    let mut map1 = LWWMap::new();
    let mut map2 = LWWMap::new();

    let ts1 = current_timestamp();
    map1.insert("Apples".to_string(), 5, ts1);

    let ts2 = current_timestamp();
    map2.insert("Bananas".to_string(), 10, ts2);

    map1.merge(&map2);

    println!("{:?}", map1);
}
