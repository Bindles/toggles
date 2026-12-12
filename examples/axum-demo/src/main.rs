//! Serve the demo on `127.0.0.1:3000`.

use axum_demo::{app, flags};

#[tokio::main]
async fn main() {
    let address = "127.0.0.1:3000";
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("bind 127.0.0.1:3000");

    println!("axum-demo on http://{address}");

    axum::serve(listener, app(flags().await))
        .await
        .expect("serve the demo");
}
