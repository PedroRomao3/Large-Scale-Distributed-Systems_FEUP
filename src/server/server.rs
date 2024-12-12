pub struct Server {
    pub id: String,
    pub port: String,
}

impl Server {
    pub fn new(id: String, port: String) -> Self {
        Server { id, port }
    }
}