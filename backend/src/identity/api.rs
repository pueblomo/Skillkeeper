use super::{
    domain::{self, RateWindow, SESSION_SECONDS},
    repository::{self, NewSession, User},
};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::{
    fmt::Display,
    sync::{Arc, Mutex, PoisonError},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tower_http::set_header::SetResponseHeaderLayer;

const COOKIE: &str = "skillkeeper_session";
/// Each Argon2 hash takes 19 MiB, so only one runs at a time.
static HASHING: Mutex<()> = Mutex::new(());

/// No `Debug`: it holds the setup token.
pub struct AuthSettings {
    pub pool: SqlitePool,
    /// `None` refuses setup.
    pub setup_token: Option<String>,
    pub secure_cookies: bool,
}

/// The signed-in user. Protected handlers read it as `Extension<Owner>`; never from the request.
#[derive(Clone)]
pub struct Owner {
    pub user_id: String,
    pub username: String,
    pub session_id: String,
    csrf_token: String,
}

struct AppState {
    auth: AuthSettings,
    attempts: Mutex<RateWindow>,
}

type Shared = State<Arc<AppState>>;

struct ApiError(StatusCode, &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Body {
            error: &'static str,
        }
        (self.0, Json(Body { error: self.1 })).into_response()
    }
}

const UNAUTHENTICATED: ApiError = ApiError(StatusCode::UNAUTHORIZED, "unauthenticated");

/// Log the cause, never request data, and tell the client nothing.
fn internal(error: impl Display) -> ApiError {
    eprintln!("Request failed: {error}");
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, "internal")
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        internal(error)
    }
}

pub async fn setup_required(pool: &SqlitePool) -> sqlx::Result<bool> {
    Ok(!repository::has_users(pool).await?)
}

/// The routes under `/api/v1`. New owner-scoped routes belong in `protected`.
pub fn router(auth: AuthSettings) -> Router {
    let state = Arc::new(AppState {
        auth,
        attempts: Mutex::default(),
    });
    let protected = Router::new()
        .route("/auth/session", get(session))
        .route("/auth/logout", post(logout))
        .route("/auth/sessions", get(sessions))
        .route("/auth/sessions/{id}", delete(revoke))
        .route_layer(middleware::from_fn_with_state(state.clone(), authenticate));
    Router::new()
        .route("/auth/setup", get(setup_status).post(setup))
        .route("/auth/login", post(login))
        .merge(protected)
        // Own fallback, so unknown paths pass through the `no-store` layer too.
        .fallback(|| async { StatusCode::NOT_FOUND })
        .with_state(state)
        .layer(DefaultBodyLimit::max(4096))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
}

fn now() -> Result<i64, ApiError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(internal)?;
    i64::try_from(elapsed.as_secs()).map_err(internal)
}

fn random_hex<const BYTES: usize>() -> Result<String, ApiError> {
    let mut bytes = [0; BYTES];
    getrandom::fill(&mut bytes).map_err(internal)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn digest(secret: &str) -> Vec<u8> {
    Sha256::digest(secret.as_bytes()).to_vec()
}

async fn hashing<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(move || {
        let _one_at_a_time = HASHING.lock().unwrap_or_else(PoisonError::into_inner);
        work()
    })
    .await
    .map_err(internal)
}

fn limit(state: &AppState) -> Result<(), ApiError> {
    let allowed = state
        .attempts
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .allow(Instant::now());
    if allowed {
        Ok(())
    } else {
        Err(ApiError(StatusCode::TOO_MANY_REQUESTS, "rate_limited"))
    }
}

fn cookie(state: &AppState, value: &str, max_age: i64) -> String {
    let secure = if state.auth.secure_cookies {
        "; Secure"
    } else {
        ""
    };
    format!("{COOKIE}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{secure}")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    user_id: String,
    username: String,
    csrf_token: String,
}

async fn start_session(
    state: &AppState,
    status: StatusCode,
    user: User,
) -> Result<Response, ApiError> {
    let token = random_hex::<32>()?;
    let csrf_token = random_hex::<32>()?;
    let created_at = now()?;
    repository::create_session(
        &state.auth.pool,
        &NewSession {
            id: &random_hex::<16>()?,
            user_id: &user.id,
            token_hash: &digest(&token),
            csrf_token: &csrf_token,
            created_at,
            expires_at: created_at + SESSION_SECONDS,
        },
    )
    .await?;
    let headers = [(header::SET_COOKIE, cookie(state, &token, SESSION_SECONDS))];
    let body = Json(Account {
        user_id: user.id,
        username: user.username,
        csrf_token,
    });
    Ok((status, headers, body).into_response())
}

async fn setup_status(State(state): Shared) -> Result<Response, ApiError> {
    #[derive(Serialize)]
    struct Setup {
        required: bool,
    }
    let required = setup_required(&state.auth.pool).await?;
    Ok(Json(Setup { required }).into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetupRequest {
    setup_token: String,
    username: String,
    password: String,
}

async fn setup(
    State(state): Shared,
    Json(request): Json<SetupRequest>,
) -> Result<Response, ApiError> {
    const INITIALIZED: ApiError = ApiError(StatusCode::CONFLICT, "already_initialized");
    limit(&state)?;
    if !setup_required(&state.auth.pool).await? {
        return Err(INITIALIZED);
    }
    // Digests are compared, so timing says nothing about the token itself.
    let accepted = state
        .auth
        .setup_token
        .as_deref()
        .is_some_and(|token| digest(token) == digest(&request.setup_token));
    if !accepted {
        return Err(ApiError(StatusCode::FORBIDDEN, "invalid_setup_token"));
    }
    let invalid = ApiError(StatusCode::BAD_REQUEST, "invalid_input");
    let Some(username) = domain::username(&request.username) else {
        return Err(invalid);
    };
    if !domain::valid_password(&request.password) {
        return Err(invalid);
    }
    let password = request.password;
    let password_hash = hashing(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
    })
    .await?
    .map_err(internal)?;
    let user = User {
        id: random_hex::<16>()?,
        username: username.to_owned(),
        password_hash,
    };
    if !repository::create_first_user(&state.auth.pool, &user, now()?).await? {
        return Err(INITIALIZED);
    }
    start_session(&state, StatusCode::CREATED, user).await
}

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

async fn login(
    State(state): Shared,
    Json(request): Json<LoginRequest>,
) -> Result<Response, ApiError> {
    limit(&state)?;
    let user = repository::find_user(&state.auth.pool, request.username.trim()).await?;
    let stored = user.as_ref().map(|user| user.password_hash.clone());
    let password = request.password;
    let verified = hashing(move || match stored {
        Some(stored) => PasswordHash::new(&stored).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        }),
        // An unknown user costs the same Argon2 work as a wrong password.
        None => {
            let _ = Argon2::default().hash_password(password.as_bytes());
            false
        }
    })
    .await?;
    match user {
        Some(user) if verified => start_session(&state, StatusCode::OK, user).await,
        _ => Err(ApiError(StatusCode::UNAUTHORIZED, "invalid_credentials")),
    }
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

async fn authenticate(
    State(state): Shared,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let Some(token) = session_token(request.headers()) else {
        return Err(UNAUTHENTICATED);
    };
    let token_hash = digest(token);
    let Some(session) = repository::find_session(&state.auth.pool, &token_hash, now()?).await?
    else {
        return Err(UNAUTHENTICATED);
    };
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        let sent = request
            .headers()
            .get("x-csrf-token")
            .and_then(|value| value.to_str().ok());
        if sent.map(digest) != Some(digest(&session.csrf_token)) {
            return Err(ApiError(StatusCode::FORBIDDEN, "csrf_failed"));
        }
    }
    request.extensions_mut().insert(Owner {
        user_id: session.user_id,
        username: session.username,
        session_id: session.id,
        csrf_token: session.csrf_token,
    });
    Ok(next.run(request).await)
}

async fn session(Extension(owner): Extension<Owner>) -> Json<Account> {
    Json(Account {
        user_id: owner.user_id,
        username: owner.username,
        csrf_token: owner.csrf_token,
    })
}

async fn logout(
    State(state): Shared,
    Extension(owner): Extension<Owner>,
) -> Result<Response, ApiError> {
    repository::delete_session(&state.auth.pool, &owner.session_id, &owner.user_id).await?;
    let headers = [(header::SET_COOKIE, cookie(&state, "", 0))];
    Ok((StatusCode::NO_CONTENT, headers).into_response())
}

async fn sessions(
    State(state): Shared,
    Extension(owner): Extension<Owner>,
) -> Result<Response, ApiError> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Entry {
        id: String,
        created_at: i64,
        expires_at: i64,
        current: bool,
    }
    let entries: Vec<Entry> = repository::list_sessions(&state.auth.pool, &owner.user_id, now()?)
        .await?
        .into_iter()
        .map(|(id, created_at, expires_at)| Entry {
            current: id == owner.session_id,
            id,
            created_at,
            expires_at,
        })
        .collect();
    Ok(Json(entries).into_response())
}

async fn revoke(
    State(state): Shared,
    Extension(owner): Extension<Owner>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    if repository::delete_session(&state.auth.pool, &id, &owner.user_id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(StatusCode::NOT_FOUND, "not_found"))
    }
}

#[cfg(test)]
mod tests {
    use super::hashing;
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        thread,
        time::Duration,
    };

    #[tokio::test]
    async fn hashing_runs_one_at_a_time() {
        static RUNNING: AtomicUsize = AtomicUsize::new(0);
        fn work() -> usize {
            let running = RUNNING.fetch_add(1, Ordering::SeqCst) + 1;
            thread::sleep(Duration::from_millis(20));
            RUNNING.fetch_sub(1, Ordering::SeqCst);
            running
        }
        let (a, b, c, d) = tokio::join!(hashing(work), hashing(work), hashing(work), hashing(work));
        for running in [a, b, c, d] {
            assert_eq!(running.ok(), Some(1));
        }
    }
}
