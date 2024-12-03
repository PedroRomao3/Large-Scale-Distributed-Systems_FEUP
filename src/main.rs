mod hash_ring;
mod hash_util;
mod router;

use router::Router;

fn main() {
    let mut router = Router::new(3);

    // Add servers to the hash ring
    router.add_server("ServerA");
    router.add_server("ServerB");
    router.add_server("ServerC");

    println!("Router started. Listening for requests...");
    router.handle_requests();
}
