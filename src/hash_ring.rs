use std::collections::BTreeMap;

pub struct Server {
    pub id: String,
    pub port: String,
}

impl Server {
    pub fn new(id: String, port: String) -> Self {
        Server { id, port }
    }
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

    pub fn get_replicas(&self, server_id: &str) -> Vec<String> {
        let mut replicas = Vec::new();
        let mut found_primary = false;
    
        for (_, id) in self.ring.iter() {
            if id == server_id {
                found_primary = true;
            } else if found_primary && replicas.len() < (self.replicas - 1) as usize {
                replicas.push(id.clone());
            }
        }
    
        // If fewer replicas were found (ring is small), wrap around
        for (_, id) in self.ring.iter() {
            if replicas.len() < (self.replicas - 1) as usize {
                replicas.push(id.clone());
            } else {
                break;
            }
        }
    
        replicas
    }
    

}

