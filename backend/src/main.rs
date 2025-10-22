mod auth;
mod db;
mod models;

use axum::{
    extract::{Form, Query, State},
    response::{Html, IntoResponse, Redirect},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tera::Tera;
use tower_http::services::ServeDir;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use models::{AuthResponse, LoginRequest, RegisterRequest, UserInfo};

// Application state
#[derive(Clone)]
struct AppState {
    templates: Arc<Tera>,
    db: SqlitePool,
}

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "rust_learning_platform=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load templates
    let templates = match Tera::new("templates/**/*.html") {
        Ok(t) => Arc::new(t),
        Err(e) => {
            eprintln!("Template parsing error: {}", e);
            std::process::exit(1);
        }
    };

    // Initialize database
    let db = match db::create_pool().await {
        Ok(pool) => {
            tracing::info!("Database pool created successfully");
            pool
        }
        Err(e) => {
            eprintln!("Failed to create database pool: {}", e);
            std::process::exit(1);
        }
    };

    // Run migrations
    if let Err(e) = db::run_migrations(&db).await {
        eprintln!("Failed to run migrations: {}", e);
        std::process::exit(1);
    }

    // Create application state
    let state = AppState { templates, db };

    // Build router
    let app = Router::new()
        .route("/", get(index))
        .route("/health", get(health_check))
        .route("/register", get(register_page).post(register))
        .route("/login", get(login_page).post(login))
        .route("/api/auth/register", post(api_register))
        .route("/api/auth/login", post(api_login))
        .nest_service("/static", ServeDir::new("static"))
        .with_state(state);

    // Start server
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .unwrap();

    tracing::info!("Server running at http://127.0.0.1:3000");

    axum::serve(listener, app).await.unwrap();
}

// Route handlers
async fn index(axum::extract::State(state): axum::extract::State<AppState>) -> impl IntoResponse {
    let mut context = tera::Context::new();
    context.insert("title", "Rust Learning Platform");
    context.insert("page", "home");

    match state.templates.render("index.html", &context) {
        Ok(html) => Html(html).into_response(),
        Err(e) => {
            tracing::error!("Template error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Template error: {}", e),
            )
                .into_response()
        }
    }
}

async fn health_check() -> impl IntoResponse {
    axum::Json(serde_json::json!({
        "status": "healthy",
        "service": "rust-learning-platform"
    }))
}

// Registration page
async fn register_page(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let mut context = tera::Context::new();
    context.insert("title", "Register - Rust Learning Platform");
    context.insert("page", "register");

    if let Some(error) = params.get("error") {
        context.insert("error", error);
    }

    match state.templates.render("register.html", &context) {
        Ok(html) => Html(html).into_response(),
        Err(e) => {
            tracing::error!("Template error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Template error: {}", e),
            )
                .into_response()
        }
    }
}

// Login page
async fn login_page(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let mut context = tera::Context::new();
    context.insert("title", "Login - Rust Learning Platform");
    context.insert("page", "login");

    if let Some(error) = params.get("error") {
        context.insert("error", error);
    }
    if let Some(success) = params.get("success") {
        context.insert("success", success);
    }

    match state.templates.render("login.html", &context) {
        Ok(html) => Html(html).into_response(),
        Err(e) => {
            tracing::error!("Template error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Template error: {}", e),
            )
                .into_response()
        }
    }
}

// Handle registration form submission
async fn register(
    State(state): State<AppState>,
    Form(req): Form<RegisterRequest>,
) -> impl IntoResponse {
    // Validate input
    if req.email.is_empty() || req.username.is_empty() || req.password.is_empty() {
        return Redirect::to("/register?error=missing_fields").into_response();
    }

    if req.password.len() < 6 {
        return Redirect::to("/register?error=password_too_short").into_response();
    }

    // Hash password
    let password_hash = match auth::hash_password(&req.password) {
        Ok(hash) => hash,
        Err(e) => {
            tracing::error!("Password hashing error: {}", e);
            return Redirect::to("/register?error=server_error").into_response();
        }
    };

    // Default role to student if not provided
    let role = req.role.unwrap_or_else(|| "student".to_string());

    // Validate role
    if role != "student" && role != "instructor" {
        return Redirect::to("/register?error=invalid_role").into_response();
    }

    // Insert user into database
    let result = sqlx::query(
        "INSERT INTO users (email, username, password_hash, role) VALUES (?, ?, ?, ?)",
    )
    .bind(&req.email)
    .bind(&req.username)
    .bind(&password_hash)
    .bind(&role)
    .execute(&state.db)
    .await;

    match result {
        Ok(_) => {
            tracing::info!("New user registered: {}", req.username);
            Redirect::to("/login?success=registered").into_response()
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            if e.to_string().contains("UNIQUE constraint failed") {
                Redirect::to("/register?error=user_exists").into_response()
            } else {
                Redirect::to("/register?error=server_error").into_response()
            }
        }
    }
}

// Handle login form submission
async fn login(
    State(state): State<AppState>,
    Form(req): Form<LoginRequest>,
) -> impl IntoResponse {
    // Validate input
    if req.email.is_empty() || req.password.is_empty() {
        return Redirect::to("/login?error=missing_fields").into_response();
    }

    // Find user by email
    let user_result = sqlx::query_as::<_, models::User>("SELECT * FROM users WHERE email = ?")
        .bind(&req.email)
        .fetch_one(&state.db)
        .await;

    let user = match user_result {
        Ok(user) => user,
        Err(_) => {
            return Redirect::to("/login?error=invalid_credentials").into_response();
        }
    };

    // Verify password
    let password_valid = match auth::verify_password(&req.password, &user.password_hash) {
        Ok(valid) => valid,
        Err(e) => {
            tracing::error!("Password verification error: {}", e);
            return Redirect::to("/login?error=server_error").into_response();
        }
    };

    if !password_valid {
        return Redirect::to("/login?error=invalid_credentials").into_response();
    }

    // For now, just redirect to homepage on success
    // In Stage 3, we'll add proper session management
    tracing::info!("User logged in: {}", user.username);
    Redirect::to("/?success=logged_in").into_response()
}

// API endpoint for registration (JSON)
async fn api_register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> impl IntoResponse {
    // Validate input
    if req.email.is_empty() || req.username.is_empty() || req.password.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "All fields are required"})),
        )
            .into_response();
    }

    if req.password.len() < 6 {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Password must be at least 6 characters"})),
        )
            .into_response();
    }

    // Hash password
    let password_hash = match auth::hash_password(&req.password) {
        Ok(hash) => hash,
        Err(e) => {
            tracing::error!("Password hashing error: {}", e);
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Internal server error"})),
            )
                .into_response();
        }
    };

    let role = req.role.unwrap_or_else(|| "student".to_string());

    // Insert user
    let result = sqlx::query(
        "INSERT INTO users (email, username, password_hash, role) VALUES (?, ?, ?, ?)",
    )
    .bind(&req.email)
    .bind(&req.username)
    .bind(&password_hash)
    .bind(&role)
    .execute(&state.db)
    .await;

    match result {
        Ok(_) => {
            // Fetch the created user
            let user = sqlx::query_as::<_, models::User>("SELECT * FROM users WHERE email = ?")
                .bind(&req.email)
                .fetch_one(&state.db)
                .await
                .unwrap();

            // Create JWT token
            let token = auth::create_jwt(user.id, &user.email, &user.username, &user.role).unwrap();

            (
                axum::http::StatusCode::CREATED,
                Json(AuthResponse {
                    token,
                    user: user.into(),
                }),
            )
                .into_response()
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            let error_msg = if e.to_string().contains("UNIQUE constraint failed") {
                "User with this email or username already exists"
            } else {
                "Internal server error"
            };
            (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": error_msg})),
            )
                .into_response()
        }
    }
}

// API endpoint for login (JSON)
async fn api_login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> impl IntoResponse {
    // Find user
    let user_result = sqlx::query_as::<_, models::User>("SELECT * FROM users WHERE email = ?")
        .bind(&req.email)
        .fetch_one(&state.db)
        .await;

    let user = match user_result {
        Ok(user) => user,
        Err(_) => {
            return (
                axum::http::StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "Invalid credentials"})),
            )
                .into_response();
        }
    };

    // Verify password
    let password_valid = match auth::verify_password(&req.password, &user.password_hash) {
        Ok(valid) => valid,
        Err(e) => {
            tracing::error!("Password verification error: {}", e);
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Internal server error"})),
            )
                .into_response();
        }
    };

    if !password_valid {
        return (
            axum::http::StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "Invalid credentials"})),
        )
            .into_response();
    }

    // Create JWT token
    let token = match auth::create_jwt(user.id, &user.email, &user.username, &user.role) {
        Ok(token) => token,
        Err(e) => {
            tracing::error!("JWT creation error: {}", e);
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Internal server error"})),
            )
                .into_response();
        }
    };

    (
        axum::http::StatusCode::OK,
        Json(AuthResponse {
            token,
            user: user.into(),
        }),
    )
        .into_response()
}
