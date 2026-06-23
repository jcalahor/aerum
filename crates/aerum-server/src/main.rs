use aerum_core::{Transport, serve};

fn main() {
    serve(aerum_rs::router(), Transport::ipc());
}
