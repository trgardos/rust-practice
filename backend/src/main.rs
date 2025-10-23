mod anthropic;
mod auth;
mod db;
mod middleware;
mod models;

use axum::{
    extract::{Form, Path, Query, State},
    middleware as axum_middleware,
    response::{Html, IntoResponse, Redirect},
    routing::{get, post, put},
    Extension, Json, Router,
};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tera::Tera;
use tower_http::services::ServeDir;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use models::{
    Assignment, AuthResponse, Claims, CreateAssignmentRequest, CreateSubmissionRequest,
    InstructorStats, LoginRequest, Progress, ProgressWithAssignment,
    RegisterRequest, StudentDetail, StudentWithProgress, Submission, UpdateAssignmentRequest,
    UpdateProgressRequest, User,
};

// Application state
#[derive(Clone)]
struct AppState {
    templates: Arc<Tera>,
    db: SqlitePool,
    anthropic_client: Option<Arc<anthropic::AnthropicClient>>,
}

#[tokio::main]
async fn main() {
    // Load environment variables from .env file
    if let Err(e) = dotenvy::dotenv() {
        eprintln!("Warning: Failed to load .env file: {}. Continuing without it.", e);
    }

    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "rust_learning_platform=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load templates
    let templates = match Tera::new("../templates/**/*.html") {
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

    // Initialize Anthropic API client (optional - continues without it if not configured)
    let anthropic_client = match anthropic::AnthropicClient::new() {
        Ok(client) => {
            tracing::info!("Anthropic API client initialized successfully");
            Some(Arc::new(client))
        }
        Err(e) => {
            tracing::warn!("Anthropic API client not available: {}. AI generation features will be disabled.", e);
            None
        }
    };

    // Create application state
    let state = AppState {
        templates,
        db,
        anthropic_client,
    };

    // Build router
    // Protected routes for instructors only (API endpoints)
    let instructor_api_routes = Router::new()
        .route("/api/assignments", post(create_assignment))
        .route("/api/assignments/:id", put(update_assignment).delete(delete_assignment))
        // Instructor analytics API endpoints
        .route("/api/instructor/students", get(get_all_students_progress))
        .route("/api/instructor/students/:id", get(get_student_detail))
        .route("/api/instructor/stats", get(get_instructor_stats))
        .route("/api/instructor/submissions", get(get_recent_submissions))
        // AI-powered assignment generation
        .route("/api/instructor/generate-assignment", post(generate_assignment))
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::instructor_only,
        ))
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::auth_middleware,
        ));

    // Protected routes for authenticated users (students and instructors) - API only
    let authenticated_api_routes = Router::new()
        .route("/api/assignments/:id/submit", post(submit_assignment))
        .route("/api/assignments/:id/progress", put(update_assignment_progress))
        .route("/api/progress", get(get_user_progress))
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::auth_middleware,
        ));

    let app = Router::new()
        .route("/", get(index))
        .route("/health", get(health_check))
        .route("/register", get(register_page).post(register))
        .route("/login", get(login_page).post(login))
        .route("/api/auth/register", post(api_register))
        .route("/api/auth/login", post(api_login))
        // Public assignment viewing
        .route("/assignments", get(assignments_page))
        .route("/assignments/:id", get(assignment_detail_page))
        .route("/api/assignments", get(list_assignments))
        .route("/api/assignments/:id", get(get_assignment))
        // Dashboard HTML pages (public, but JS checks auth)
        .route("/dashboard", get(dashboard_page))
        .route("/instructor/dashboard", get(instructor_dashboard_page))
        .route("/instructor/generate", get(generate_assignment_page))
        // Merge protected routes
        .merge(instructor_api_routes)
        .merge(authenticated_api_routes)
        .nest_service("/static", ServeDir::new("../static"))
        .with_state(state);

    // Start server
    let listener = match tokio::net::TcpListener::bind("127.0.0.1:3000").await {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("Failed to bind to 127.0.0.1:3000: {}", e);
            eprintln!("Make sure no other server is running on port 3000.");
            eprintln!("You can check with: lsof -i :3000");
            std::process::exit(1);
        }
    };

    tracing::info!("Server running at http://127.0.0.1:3000");

    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Server error: {}", e);
        std::process::exit(1);
    }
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

// ========== Assignment Handlers ==========

// List all assignments (public)
async fn list_assignments(State(state): State<AppState>) -> impl IntoResponse {
    let assignments = sqlx::query_as::<_, Assignment>(
        "SELECT * FROM assignments ORDER BY chapter ASC, order_index ASC",
    )
    .fetch_all(&state.db)
    .await;

    match assignments {
        Ok(assignments) => Json(assignments).into_response(),
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to fetch assignments"})),
            )
                .into_response()
        }
    }
}

// Get single assignment by ID (public)
async fn get_assignment(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let assignment = sqlx::query_as::<_, Assignment>("SELECT * FROM assignments WHERE id = ?")
        .bind(id)
        .fetch_one(&state.db)
        .await;

    match assignment {
        Ok(assignment) => Json(assignment).into_response(),
        Err(_) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Assignment not found"})),
        )
            .into_response(),
    }
}

// Create new assignment (instructor only)
async fn create_assignment(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(req): Json<CreateAssignmentRequest>,
) -> impl IntoResponse {
    // Validate input
    if req.title.is_empty() || req.description.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Title and description are required"})),
        )
            .into_response();
    }

    if !["beginner", "intermediate", "advanced"].contains(&req.difficulty.as_str()) {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Invalid difficulty level"})),
        )
            .into_response();
    }

    let user_id: i64 = claims.sub.parse().unwrap_or(0);
    let order_index = req.order_index.unwrap_or(0);

    let result = sqlx::query(
        "INSERT INTO assignments (title, description, chapter, difficulty, starter_code, solution_template, test_cases, hints, order_index, created_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&req.title)
    .bind(&req.description)
    .bind(req.chapter)
    .bind(&req.difficulty)
    .bind(&req.starter_code)
    .bind(&req.solution_template)
    .bind(&req.test_cases)
    .bind(&req.hints)
    .bind(order_index)
    .bind(user_id)
    .execute(&state.db)
    .await;

    match result {
        Ok(result) => {
            let assignment_id = result.last_insert_rowid();
            tracing::info!("Assignment created with ID: {}", assignment_id);

            // Fetch the created assignment
            let assignment = sqlx::query_as::<_, Assignment>(
                "SELECT * FROM assignments WHERE id = ?",
            )
            .bind(assignment_id)
            .fetch_one(&state.db)
            .await
            .unwrap();

            (axum::http::StatusCode::CREATED, Json(assignment)).into_response()
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to create assignment"})),
            )
                .into_response()
        }
    }
}

// Update assignment (instructor only)
async fn update_assignment(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateAssignmentRequest>,
) -> impl IntoResponse {
    // Check if assignment exists
    let existing = sqlx::query_as::<_, Assignment>("SELECT * FROM assignments WHERE id = ?")
        .bind(id)
        .fetch_one(&state.db)
        .await;

    if existing.is_err() {
        return (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Assignment not found"})),
        )
            .into_response();
    }

    let mut existing = existing.unwrap();

    // Update fields if provided
    if let Some(title) = req.title {
        existing.title = title;
    }
    if let Some(description) = req.description {
        existing.description = description;
    }
    if let Some(chapter) = req.chapter {
        existing.chapter = chapter;
    }
    if let Some(difficulty) = req.difficulty {
        if !["beginner", "intermediate", "advanced"].contains(&difficulty.as_str()) {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "Invalid difficulty level"})),
            )
                .into_response();
        }
        existing.difficulty = difficulty;
    }
    if req.starter_code.is_some() {
        existing.starter_code = req.starter_code;
    }
    if req.solution_template.is_some() {
        existing.solution_template = req.solution_template;
    }
    if req.test_cases.is_some() {
        existing.test_cases = req.test_cases;
    }
    if req.hints.is_some() {
        existing.hints = req.hints;
    }
    if let Some(order_index) = req.order_index {
        existing.order_index = order_index;
    }

    let result = sqlx::query(
        "UPDATE assignments
         SET title = ?, description = ?, chapter = ?, difficulty = ?,
             starter_code = ?, solution_template = ?, test_cases = ?, hints = ?,
             order_index = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?"
    )
    .bind(&existing.title)
    .bind(&existing.description)
    .bind(existing.chapter)
    .bind(&existing.difficulty)
    .bind(&existing.starter_code)
    .bind(&existing.solution_template)
    .bind(&existing.test_cases)
    .bind(&existing.hints)
    .bind(existing.order_index)
    .bind(id)
    .execute(&state.db)
    .await;

    match result {
        Ok(_) => {
            // Fetch updated assignment
            let assignment = sqlx::query_as::<_, Assignment>(
                "SELECT * FROM assignments WHERE id = ?",
            )
            .bind(id)
            .fetch_one(&state.db)
            .await
            .unwrap();

            Json(assignment).into_response()
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to update assignment"})),
            )
                .into_response()
        }
    }
}

// Delete assignment (instructor only)
async fn delete_assignment(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let result = sqlx::query("DELETE FROM assignments WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await;

    match result {
        Ok(result) => {
            if result.rows_affected() == 0 {
                (
                    axum::http::StatusCode::NOT_FOUND,
                    Json(serde_json::json!({"error": "Assignment not found"})),
                )
                    .into_response()
            } else {
                tracing::info!("Assignment {} deleted", id);
                (
                    axum::http::StatusCode::OK,
                    Json(serde_json::json!({"message": "Assignment deleted successfully"})),
                )
                    .into_response()
            }
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to delete assignment"})),
            )
                .into_response()
        }
    }
}

// Assignment list page (HTML)
async fn assignments_page(State(state): State<AppState>) -> impl IntoResponse {
    let mut context = tera::Context::new();
    context.insert("title", "Assignments - Rust Learning Platform");
    context.insert("page", "assignments");

    // Fetch all assignments grouped by chapter
    let assignments_result = sqlx::query_as::<_, Assignment>(
        "SELECT * FROM assignments ORDER BY chapter ASC, order_index ASC",
    )
    .fetch_all(&state.db)
    .await;

    match assignments_result {
        Ok(assignments) => {
            context.insert("assignments", &assignments);
        }
        Err(e) => {
            tracing::error!("Failed to fetch assignments: {}", e);
            context.insert("error", "Failed to load assignments");
        }
    }

    match state.templates.render("assignments.html", &context) {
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

// Assignment detail page (HTML)
async fn assignment_detail_page(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let mut context = tera::Context::new();

    // Fetch the assignment
    let assignment_result = sqlx::query_as::<_, Assignment>("SELECT * FROM assignments WHERE id = ?")
        .bind(id)
        .fetch_one(&state.db)
        .await;

    match assignment_result {
        Ok(assignment) => {
            context.insert("title", &format!("{} - Rust Learning Platform", assignment.title));
            context.insert("page", "assignment");
            context.insert("assignment", &assignment);

            match state.templates.render("assignment_detail.html", &context) {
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
        Err(_) => {
            // Assignment not found - render 404 page or redirect
            (
                axum::http::StatusCode::NOT_FOUND,
                Html("<h1>Assignment not found</h1><p><a href='/assignments'>Back to assignments</a></p>"),
            )
                .into_response()
        }
    }
}

// ========== Submission & Progress Handlers ==========

// Submit code for an assignment
async fn submit_assignment(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(assignment_id): Path<i64>,
    Json(req): Json<CreateSubmissionRequest>,
) -> impl IntoResponse {
    let user_id: i64 = claims.sub.parse().unwrap_or(0);

    // Check if assignment exists
    let assignment_exists = sqlx::query("SELECT id FROM assignments WHERE id = ?")
        .bind(assignment_id)
        .fetch_optional(&state.db)
        .await;

    if assignment_exists.is_err() || assignment_exists.unwrap().is_none() {
        return (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Assignment not found"})),
        )
            .into_response();
    }

    let status = req.status.unwrap_or_else(|| "attempted".to_string());

    // Insert submission
    let result = sqlx::query(
        "INSERT INTO submissions (user_id, assignment_id, code, status, output)
         VALUES (?, ?, ?, ?, ?)"
    )
    .bind(user_id)
    .bind(assignment_id)
    .bind(&req.code)
    .bind(&status)
    .bind(&req.output)
    .execute(&state.db)
    .await;

    match result {
        Ok(result) => {
            let submission_id = result.last_insert_rowid();

            // Update or create progress record
            let progress_status = if status == "completed" { "completed" } else { "in_progress" };

            let _ = sqlx::query(
                "INSERT INTO progress (user_id, assignment_id, status, last_accessed, completed_at)
                 VALUES (?, ?, ?, CURRENT_TIMESTAMP, CASE WHEN ? = 'completed' THEN CURRENT_TIMESTAMP ELSE NULL END)
                 ON CONFLICT(user_id, assignment_id) DO UPDATE SET
                    status = excluded.status,
                    last_accessed = CURRENT_TIMESTAMP,
                    completed_at = CASE WHEN excluded.status = 'completed' THEN CURRENT_TIMESTAMP ELSE completed_at END"
            )
            .bind(user_id)
            .bind(assignment_id)
            .bind(progress_status)
            .bind(progress_status)
            .execute(&state.db)
            .await;

            tracing::info!("Submission {} created for user {} on assignment {}", submission_id, user_id, assignment_id);

            // Fetch the created submission
            let submission = sqlx::query_as::<_, Submission>("SELECT * FROM submissions WHERE id = ?")
                .bind(submission_id)
                .fetch_one(&state.db)
                .await
                .unwrap();

            (axum::http::StatusCode::CREATED, Json(submission)).into_response()
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to create submission"})),
            )
                .into_response()
        }
    }
}

// Update progress for an assignment
async fn update_assignment_progress(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(assignment_id): Path<i64>,
    Json(req): Json<UpdateProgressRequest>,
) -> impl IntoResponse {
    let user_id: i64 = claims.sub.parse().unwrap_or(0);

    // Validate status
    if !["not_started", "in_progress", "completed"].contains(&req.status.as_str()) {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Invalid status"})),
        )
            .into_response();
    }

    // Update or insert progress
    let result = sqlx::query(
        "INSERT INTO progress (user_id, assignment_id, status, last_accessed, completed_at)
         VALUES (?, ?, ?, CURRENT_TIMESTAMP, CASE WHEN ? = 'completed' THEN CURRENT_TIMESTAMP ELSE NULL END)
         ON CONFLICT(user_id, assignment_id) DO UPDATE SET
            status = excluded.status,
            last_accessed = CURRENT_TIMESTAMP,
            completed_at = CASE WHEN excluded.status = 'completed' THEN CURRENT_TIMESTAMP ELSE completed_at END"
    )
    .bind(user_id)
    .bind(assignment_id)
    .bind(&req.status)
    .bind(&req.status)
    .execute(&state.db)
    .await;

    match result {
        Ok(_) => {
            let progress = sqlx::query_as::<_, Progress>(
                "SELECT * FROM progress WHERE user_id = ? AND assignment_id = ?"
            )
            .bind(user_id)
            .bind(assignment_id)
            .fetch_one(&state.db)
            .await
            .unwrap();

            Json(progress).into_response()
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to update progress"})),
            )
                .into_response()
        }
    }
}

// Get user's progress for all assignments
async fn get_user_progress(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> impl IntoResponse {
    let user_id: i64 = claims.sub.parse().unwrap_or(0);

    // Fetch all assignments with progress
    let assignments_result = sqlx::query_as::<_, Assignment>(
        "SELECT * FROM assignments ORDER BY chapter ASC, order_index ASC"
    )
    .fetch_all(&state.db)
    .await;

    match assignments_result {
        Ok(assignments) => {
            let mut progress_with_assignments: Vec<ProgressWithAssignment> = Vec::new();

            for assignment in assignments {
                let progress = sqlx::query_as::<_, Progress>(
                    "SELECT * FROM progress WHERE user_id = ? AND assignment_id = ?"
                )
                .bind(user_id)
                .bind(assignment.id)
                .fetch_optional(&state.db)
                .await
                .ok()
                .flatten();

                progress_with_assignments.push(ProgressWithAssignment {
                    assignment,
                    progress,
                });
            }

            Json(progress_with_assignments).into_response()
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to fetch progress"})),
            )
                .into_response()
        }
    }
}

// Dashboard page (HTML)
async fn dashboard_page(
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut context = tera::Context::new();
    context.insert("title", "My Dashboard - Rust Learning Platform");
    context.insert("page", "dashboard");

    match state.templates.render("dashboard.html", &context) {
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

// ========== Instructor Dashboard Handlers ==========

// Instructor dashboard page (HTML)
async fn instructor_dashboard_page(
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut context = tera::Context::new();
    context.insert("title", "Instructor Dashboard - Rust Learning Platform");
    context.insert("page", "instructor_dashboard");

    match state.templates.render("instructor_dashboard.html", &context) {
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

// Get all students with their progress summary
async fn get_all_students_progress(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
) -> impl IntoResponse {
    // Get all students (exclude instructors)
    let students_result = sqlx::query_as::<_, User>(
        "SELECT * FROM users WHERE role = 'student' ORDER BY username ASC"
    )
    .fetch_all(&state.db)
    .await;

    match students_result {
        Ok(students) => {
            let mut students_with_progress: Vec<StudentWithProgress> = Vec::new();

            // Get total assignments count
            let total_assignments: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assignments")
                .fetch_one(&state.db)
                .await
                .unwrap_or(0);

            for student in students {
                // Get progress for this student
                let completed: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM progress WHERE user_id = ? AND status = 'completed'"
                )
                .bind(student.id)
                .fetch_one(&state.db)
                .await
                .unwrap_or(0);

                let in_progress: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM progress WHERE user_id = ? AND status = 'in_progress'"
                )
                .bind(student.id)
                .fetch_one(&state.db)
                .await
                .unwrap_or(0);

                // Get last activity
                let last_activity: Option<String> = sqlx::query_scalar(
                    "SELECT MAX(last_accessed) FROM progress WHERE user_id = ?"
                )
                .bind(student.id)
                .fetch_one(&state.db)
                .await
                .ok();

                students_with_progress.push(StudentWithProgress {
                    user: student.into(),
                    total_assignments,
                    completed,
                    in_progress,
                    last_activity,
                });
            }

            Json(students_with_progress).into_response()
        }
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to fetch students"})),
            )
                .into_response()
        }
    }
}

// Get detailed view of a single student
async fn get_student_detail(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
    Path(student_id): Path<i64>,
) -> impl IntoResponse {
    // Get student user
    let student_result = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(student_id)
        .fetch_one(&state.db)
        .await;

    match student_result {
        Ok(student) => {
            // Get all assignments
            let assignments = sqlx::query_as::<_, Assignment>(
                "SELECT * FROM assignments ORDER BY chapter ASC, order_index ASC"
            )
            .fetch_all(&state.db)
            .await
            .unwrap_or_default();

            // Get progress for each assignment
            let mut progress_with_assignments: Vec<ProgressWithAssignment> = Vec::new();
            for assignment in assignments {
                let progress = sqlx::query_as::<_, Progress>(
                    "SELECT * FROM progress WHERE user_id = ? AND assignment_id = ?"
                )
                .bind(student_id)
                .bind(assignment.id)
                .fetch_optional(&state.db)
                .await
                .ok()
                .flatten();

                progress_with_assignments.push(ProgressWithAssignment {
                    assignment,
                    progress,
                });
            }

            // Get all submissions
            let submissions = sqlx::query_as::<_, Submission>(
                "SELECT * FROM submissions WHERE user_id = ? ORDER BY submitted_at DESC"
            )
            .bind(student_id)
            .fetch_all(&state.db)
            .await
            .unwrap_or_default();

            let detail = StudentDetail {
                user: student.into(),
                progress: progress_with_assignments,
                submissions,
            };

            Json(detail).into_response()
        }
        Err(_) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Student not found"})),
        )
            .into_response(),
    }
}

// Get overall instructor statistics
async fn get_instructor_stats(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
) -> impl IntoResponse {
    // Total students
    let total_students: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'student'")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);

    // Total assignments
    let total_assignments: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM assignments")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);

    // Total submissions
    let total_submissions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM submissions")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);

    // Average completion rate
    let total_progress_slots = total_students * total_assignments;
    let completed_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM progress WHERE status = 'completed'")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);

    let average_completion_rate = if total_progress_slots > 0 {
        (completed_count as f64 / total_progress_slots as f64) * 100.0
    } else {
        0.0
    };

    // Active students in past week
    let active_students_week: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT user_id) FROM progress
         WHERE last_accessed >= datetime('now', '-7 days')"
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let stats = InstructorStats {
        total_students,
        total_assignments,
        total_submissions,
        average_completion_rate,
        active_students_week,
    };

    Json(stats).into_response()
}

// Get recent submissions across all students
async fn get_recent_submissions(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
) -> impl IntoResponse {
    let submissions = sqlx::query_as::<_, Submission>(
        "SELECT * FROM submissions ORDER BY submitted_at DESC LIMIT 50"
    )
    .fetch_all(&state.db)
    .await;

    match submissions {
        Ok(submissions) => Json(submissions).into_response(),
        Err(e) => {
            tracing::error!("Database error: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to fetch submissions"})),
            )
                .into_response()
        }
    }
}

// Generate assignment using Anthropic API
async fn generate_assignment(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
    Json(req): Json<models::GenerateAssignmentRequest>,
) -> impl IntoResponse {
    // Check if Anthropic client is available
    let client = match &state.anthropic_client {
        Some(client) => client,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({
                    "error": "AI generation is not available. ANTHROPIC_API_KEY not configured."
                })),
            )
                .into_response();
        }
    };

    // Validate difficulty
    let difficulty = req.difficulty.to_lowercase();
    if !["beginner", "intermediate", "advanced"].contains(&difficulty.as_str()) {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Invalid difficulty. Must be beginner, intermediate, or advanced"})),
        )
            .into_response();
    }

    tracing::info!(
        "Generating assignment: chapter={}, difficulty={}, topic={}",
        req.chapter,
        difficulty,
        req.topic
    );

    // Call Anthropic API
    match client.generate_assignment(req.chapter, &difficulty, &req.topic).await {
        Ok(assignment) => {
            tracing::info!("Successfully generated assignment: {}", assignment.title);
            Json(assignment).into_response()
        }
        Err(e) => {
            tracing::error!("Failed to generate assignment: {}", e);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": format!("Failed to generate assignment: {}", e)})),
            )
                .into_response()
        }
    }
}

// Generate assignment page (HTML)
async fn generate_assignment_page(
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut context = tera::Context::new();
    context.insert("title", "Generate Assignment - Rust Learning Platform");
    context.insert("page", "generate_assignment");

    match state.templates.render("generate_assignment.html", &context) {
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
