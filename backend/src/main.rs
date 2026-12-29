use skillkeeper::{
    AuthSettings, Config, DEFAULT_DATA_DIR, DEFAULT_MAX_UPLOAD_MB, app_with_uploads, identity,
    open_database, outbox,
};
use std::{env, error::Error, future::Future, io, path::PathBuf};
use tokio::net::TcpListener;

/// Errors name the variable only: its value may be a secret.
fn variable(name: &str) -> Result<Option<String>, String> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(format!("{name} is not valid UTF-8")),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let bind = variable("SKILLKEEPER_BIND_ADDR")?;
    let static_dir = env::var_os("SKILLKEEPER_STATIC_DIR").map(PathBuf::from);
    let config = Config::new(bind.as_deref(), static_dir)?;
    let setup_token = variable("SKILLKEEPER_SETUP_TOKEN")?.filter(|token| !token.is_empty());
    if setup_token
        .as_ref()
        .is_some_and(|token| token.chars().count() < 16)
    {
        return Err("SKILLKEEPER_SETUP_TOKEN must have at least 16 characters".into());
    }
    let secure_cookies = match variable("SKILLKEEPER_COOKIE_SECURE")?.as_deref() {
        None | Some("true") => true,
        Some("false") => false,
        Some(_) => return Err("SKILLKEEPER_COOKIE_SECURE must be `true` or `false`".into()),
    };
    let max_upload_mb = match variable("SKILLKEEPER_MAX_UPLOAD_MB")? {
        None => DEFAULT_MAX_UPLOAD_MB,
        Some(value) => value
            .parse()
            .ok()
            .filter(|megabytes| (1..=1024).contains(megabytes))
            .ok_or("SKILLKEEPER_MAX_UPLOAD_MB must be a whole number from 1 to 1024")?,
    };
    let data_dir = env::var_os("SKILLKEEPER_DATA_DIR")
        .map_or_else(|| PathBuf::from(DEFAULT_DATA_DIR), PathBuf::from);
    let pool = open_database(&data_dir)
        .await
        .map_err(|error| -> Box<dyn Error> { error })?;
    if setup_token.is_none() && identity::setup_required(&pool).await? {
        eprintln!("Setup is disabled: set SKILLKEEPER_SETUP_TOKEN to create the first account");
    }
    let auth = AuthSettings {
        pool: pool.clone(),
        setup_token,
        secure_cookies,
    };
    let router = app_with_uploads(&config.static_dir, auth, max_upload_mb)?;
    let listener = TcpListener::bind(config.bind).await?;
    let shutdown = shutdown_signal()?;
    eprintln!("Skillkeeper listening on {}", listener.local_addr()?);
    // No consumer yet: events stay untouched and the first one gets them all.
    let worker = tokio::spawn(outbox::run(pool.clone(), Vec::new(), outbox::POLL_INTERVAL));
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown)
        .await?;
    worker.abort();
    if let Err(error) = worker.await
        && !error.is_cancelled()
    {
        eprintln!("Outbox worker failed: {error}");
    }
    pool.close().await;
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
