use crate::ListId;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashSet};
use std::hash::{Hash, Hasher};
use uuid::Uuid;

#[derive(Debug, Clone, Hash, Eq, PartialEq, serde::Deserialize)]
pub struct ServerId(Uuid);

impl ServerId {
    pub fn new() -> Self {
        ServerId(Uuid::new_v4())
    }

    pub fn from_uuid(uuid: Uuid) -> Self {
        ServerId(uuid)
    }

    pub fn to_string(&self) -> String {
        self.0.to_string()
    }
}

#[derive(Debug, Clone)]
pub struct Server {
    pub id: ServerId,
}

impl Server {
    pub fn new() -> Self {
        Server {
            id: ServerId::new(),
        }
    }
}

pub struct HashRing {
    pub ring: BTreeMap<u64, ServerId>,
    pub replicas: u32,
    pub servers: HashSet<ServerId>,
}

impl HashRing {
    pub fn new(replicas: u32) -> Self {
        Self {
            ring: BTreeMap::new(),
            replicas,
            servers: HashSet::new(),
        }
    }

    fn hash_key<T: Hash>(key: &T) -> u64 {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        hasher.finish()
    }

    pub fn add_server(&mut self, server: Server) {
        for i in 0..self.replicas {
            let vnode_key = format!("{}-{}", server.id.to_string(), i);
            let hash = Self::hash_key(&vnode_key);
            self.ring.insert(hash, server.id.clone());
        }
        self.servers.insert(server.id.clone());
        println!("Added server to hash ring: {:?}", server.id);
        println!("Current hash ring: {:?}", self.ring);
    }

    pub fn remove_server(&mut self, server_id: &ServerId) {
        self.servers.remove(server_id);

        // Remove virtual nodes
        for i in 0..self.replicas {
            let vnode_key = format!("{}-{}", server_id.to_string(), i);
            let hash = Self::hash_key(&vnode_key);
            self.ring.remove(&hash);
        }
    }

    pub fn get_servers_for_key(&self, list_id: &ListId, count: usize) -> Option<Vec<ServerId>> {
        if self.servers.is_empty() || count == 0 {
            return None;
        }

        let hash = Self::hash_key(list_id);
        let mut servers = Vec::new();
        let mut seen = HashSet::new();

        // Get servers starting from hash
        for (_, server_id) in self.ring.range(hash..) {
            if !seen.contains(server_id) {
                servers.push(server_id.clone());
                seen.insert(server_id);
                if servers.len() == count {
                    return Some(servers);
                }
            }
        }

        // Wrap around se necessário
        for (_, server_id) in self.ring.iter() {
            if !seen.contains(server_id) {
                servers.push(server_id.clone());
                seen.insert(server_id);
                if servers.len() == count {
                    return Some(servers);
                }
            }
        }

        if servers.is_empty() {
            None
        } else {
            Some(servers)
        }
    }

    pub fn server_count(&self) -> usize {
        self.servers.len()
    }

    pub fn has_server(&self, server_id: &ServerId) -> bool {
        self.servers.contains(server_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_ring_basic() {
        let mut ring = HashRing::new(3);
        let server = Server::new();
        ring.add_server(server.clone());

        assert_eq!(ring.server_count(), 1);
        assert!(ring.has_server(&server.id));
    }

    #[test]
    fn test_server_distribution() {
        let mut ring = HashRing::new(3);
        let servers: Vec<_> = (0..3).map(|_| Server::new()).collect();

        for server in servers.iter() {
            ring.add_server(server.clone());
        }

        let list_id = ListId(Uuid::new_v4());
        let assigned = ring.get_servers_for_key(&list_id, 2).unwrap();
        assert_eq!(assigned.len(), 2);
    }
}
