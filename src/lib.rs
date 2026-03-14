pub mod hash {
    pub mod hash_ring;
    pub use hash_ring::HashRing;
    pub mod hash_util;
}
pub mod database;

pub mod shoppinglist;
pub use shoppinglist::FileBackedShoppingList;
pub use shoppinglist::ItemStatus;
pub use shoppinglist::ListId;
pub use shoppinglist::NamedShoppingList;
pub use shoppinglist::ReadWriteShoppingList;
pub use shoppinglist::UserId;

mod client;
pub use client::*;
