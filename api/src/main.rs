mod auth;
mod clicks;
mod profile;
mod routes;
mod store;
mod visitor;

use std::{env, io, net::SocketAddr, path::Path, sync::Arc, time::SystemTime};

use tokio::net::TcpListener;

use crate::{auth::Owner, routes::AppState, store::Store};

#[tokio::main]
async fn main() -> io::Result<()> {
    let addr = env::var("API_ADDR").unwrap_or_else(|_| "127.0.0.1:8083".to_owned());
    let database = env::var_os("DATABASE_PATH").unwrap_or_else(|| "clicks.db".into());
    let store = Store::open(Path::new(&database)).map_err(io::Error::other)?;
    let owner = Owner::new(env::var("STATS_PASSWORD").ok().as_deref());
    if !owner.is_configured() {
        eprintln!("STATS_PASSWORD is unset or under 32 characters, so stats are refused");
    }
    let state = AppState::new(store, owner, Arc::new(SystemTime::now));

    let listener = TcpListener::bind(&addr).await?;
    println!("api listening on http://{}", listener.local_addr()?);
    let app = routes::router(state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app).await
}
