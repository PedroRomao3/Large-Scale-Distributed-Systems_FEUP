pub mod hash {
    pub mod hash_ring;
    pub use hash_ring::HashRing;
    pub mod hash_util;
}
pub mod database;
pub mod server {
    pub mod server;
    pub use server::Server;
}

pub mod shoppinglist;
pub use shoppinglist::NamedShoppingList;
