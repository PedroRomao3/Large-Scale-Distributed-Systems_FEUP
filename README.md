# SDLE Project

SDLE Project of group T04G11.

## Group members:

1. Pedro Romão (up202108660@fe.up.pt)
2. José Felisberto (up202108657@fe.up.pt)
3. Miguel Lima (up202108659@fe.up.pt)


## Instructions to run 

At ```/shopping_list``` directory:

```bash
cargo build
```

First, start the router:

```bash
cargo run --bin router
```

Then, as many servers as you want:

```bash
cargo run --bin server <port>
```

Finally, as many clients as you want:

```bash
cargo run --bin client
```

Make sure to have Rust installed on your machine.