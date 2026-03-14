// network.rs
use crate::types::{ClientError, ClientResult, Request, Response};
use zmq::{Context, Socket};

pub struct NetworkClient {
    socket: Socket,
    context: Context,
}

impl NetworkClient {
    pub fn new(address: &str) -> ClientResult<Self> {
        let context = Context::new();
        let socket = context.socket(zmq::DEALER)?;
        socket.connect(address)?;

        Ok(Self { socket, context })
    }

    pub fn send_request(&self, request: &Request) -> ClientResult<Response> {
        let request_bytes = serde_json::to_vec(request)?;
        self.socket.send_multipart(&[&request_bytes], 0)?;

        let mut items = [self.socket.as_poll_item(zmq::POLLIN)];
        if zmq::poll(&mut items, 5000)? > 0 {
            let response = self.socket.recv_multipart(0)?;
            if response.len() > 1 {
                Ok(serde_json::from_slice(&response[1])?)
            } else {
                Err(ClientError::InvalidInput("Invalid response format".into()))
            }
        } else {
            Err(ClientError::Network(zmq::Error::EAGAIN))
        }
    }

    pub fn create_polling_socket(&self) -> ClientResult<Socket> {
        let socket = self.context.socket(zmq::DEALER)?;
        socket.set_rcvtimeo(1000)?;
        socket.set_linger(0)?;
        socket.connect("tcp://localhost:5555")?;
        Ok(socket)
    }
}

impl Drop for NetworkClient {
    fn drop(&mut self) {
        self.socket.disconnect("tcp://localhost:5555").ok();
    }
}
