use skillkeeper::{Config, app};
use std::{env, error::Error, future::Future, io, path::PathBuf};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let bind = match env::var("SKILLKEEPER_BIND_ADDR") {
        Ok(value) => Some(value),
        Err(env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let static_dir = env::var_os("SKILLKEEPER_STATIC_DIR").map(PathBuf::from);
    let config = Config::new(bind.as_deref(), static_dir)?;
    let router = app(&config.static_dir)?;
    let listener = TcpListener::bind(config.bind).await?;
    let shutdown = shutdown_signal()?;
    eprintln!("Skillkeeper listening on {}", listener.local_addr()?);
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}

#[cfg(unix)]
fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => {},
            _ = tokio::signal::ctrl_c() => {},
        }
    })
}

#[cfg(not(unix))]
fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    Ok(async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            eprintln!("Shutdown signal unavailable: {error}");
        }
    })
}
