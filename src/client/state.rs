// state.rs
use crate::types::{ClientError, ClientResult};
use crate::NamedShoppingList;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

pub struct ClientState {
    current_list: Arc<Mutex<Option<NamedShoppingList>>>,
    polling_thread: Option<JoinHandle<()>>,
}
impl Clone for ClientState {
    fn clone(&self) -> Self {
        ClientState {
            current_list: self.current_list.clone(),
            polling_thread: None,
        }
    }
}
impl ClientState {
    pub fn new() -> Self {
        Self {
            current_list: Arc::new(Mutex::new(None)),
            polling_thread: None,
        }
    }

    pub fn get_list(&self) -> ClientResult<Option<NamedShoppingList>> {
        self.current_list
            .lock()
            .map_err(|_| ClientError::InvalidInput("Failed to lock list".into()))
            .map(|guard| guard.clone())
    }

    pub fn update_list(&self, list: NamedShoppingList) -> ClientResult<()> {
        self.current_list
            .lock()
            .map_err(|_| ClientError::InvalidInput("Failed to lock list".into()))
            .map(|mut guard| {
                *guard = Some(list);
            })
    }

    pub fn set_polling_thread(&mut self, thread: JoinHandle<()>) {
        self.polling_thread = Some(thread);
    }

    pub fn modify_list<F>(&self, modifier: F) -> ClientResult<bool>
    where
        F: FnOnce(&mut NamedShoppingList) -> bool,
    {
        let mut guard = self
            .current_list
            .lock()
            .map_err(|_| ClientError::InvalidInput("Failed to lock list".into()))?;

        if let Some(list) = guard.as_mut() {
            Ok(modifier(list))
        } else {
            Err(ClientError::NoActiveList)
        }
    }
}

impl Drop for ClientState {
    fn drop(&mut self) {
        if let Some(handle) = self.polling_thread.take() {
            handle.join().ok();
        }
    }
}
