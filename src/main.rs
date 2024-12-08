mod hash_ring;
mod hash_util;
mod router;
mod database;

use database::ServerDatabase;
use router::Router;

fn main() {
    let mut router = Router::new(3);

    // Add servers to the hash ring
    router.add_server("Server1");
    router.add_server("Server2");
    router.add_server("Server3");

    //let databases = ServerDatabase::setup_server_databases(3);



    println!("Router started. Listening for requests...");
    router.handle_requests();
}