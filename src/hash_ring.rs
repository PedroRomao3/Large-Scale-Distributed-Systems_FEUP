use std::collections::BTreeMap;
use crate::hash_util::hash_key;

/// Represents a single server in the hash ring.
pub struct Server {
    pub id: String,
}

/// Manages servers and their virtual nodes on the hash ring.
pub struct HashRing {
    ring: BTreeMap<u32, String>, // Maps hash values to server IDs
    replicas: u32,              // Number of virtual nodes per server
}

impl HashRing {
    pub fn new(replicas: u32) -> Self {
        Self {
            ring: BTreeMap::new(),
            replicas,
        }
    }

    pub fn add_server(&mut self, server: Server) {
        for i in 0..self.replicas {
            let vnode_key = format!("{}-{}", server.id, i);
            let hash = hash_key(&vnode_key);
            self.ring.insert(hash, server.id.clone());
        }
    }

    pub fn remove_server(&mut self, server: Server) {
        for i in 0..self.replicas {
            let vnode_key = format!("{}-{}", server.id, i);
            let hash = hash_key(&vnode_key);
            self.ring.remove(&hash);
        }
    }

    pub fn get_server(&self, key: &str) -> Option<&String> {
        let hash = hash_key(key);
        self.ring.range(hash..).next().or_else(|| self.ring.iter().next()).map(|(_, server_id)| server_id)
    }
}
