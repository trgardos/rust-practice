use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{auth, models::Claims, AppState};

// Extract user claims from Authorization header
pub async fn auth_middleware(
    State(_state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|header| header.to_str().ok());

    let token = if let Some(auth_header) = auth_header {
        if auth_header.starts_with("Bearer ") {
            auth_header.trim_start_matches("Bearer ")
        } else {
            return Err(StatusCode::UNAUTHORIZED);
        }
    } else {
        return Err(StatusCode::UNAUTHORIZED);
    };

    // Verify JWT token
    let claims = auth::verify_jwt(token).map_err(|_| StatusCode::UNAUTHORIZED)?;

    // Store claims in request extensions for handlers to access
    req.extensions_mut().insert(claims);

    Ok(next.run(req).await)
}

// Middleware to check if user is an instructor
pub async fn instructor_only(
    State(_state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, Response> {
    let claims = req
        .extensions()
        .get::<Claims>()
        .ok_or_else(|| (StatusCode::UNAUTHORIZED, "Unauthorized").into_response())?;

    if claims.role != "instructor" {
        return Err((StatusCode::FORBIDDEN, "Instructor access required").into_response());
    }

    Ok(next.run(req).await)
}
