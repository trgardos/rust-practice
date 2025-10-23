use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub role: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub username: String,
    pub password: String,
    pub role: Option<String>, // Optional, defaults to "student"
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: UserInfo,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserInfo {
    pub id: i64,
    pub email: String,
    pub username: String,
    pub role: String,
}

impl From<User> for UserInfo {
    fn from(user: User) -> Self {
        UserInfo {
            id: user.id,
            email: user.email,
            username: user.username,
            role: user.role,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,  // Subject (user id)
    pub email: String,
    pub username: String,
    pub role: String,
    pub exp: usize,   // Expiration time
}

// Assignment models
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Assignment {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub chapter: i64,
    pub difficulty: String,
    pub starter_code: Option<String>,
    pub solution_template: Option<String>,
    pub test_cases: Option<String>,
    pub hints: Option<String>,
    pub order_index: i64,
    pub created_by: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateAssignmentRequest {
    pub title: String,
    pub description: String,
    pub chapter: i64,
    pub difficulty: String,
    pub starter_code: Option<String>,
    pub solution_template: Option<String>,
    pub test_cases: Option<String>,
    pub hints: Option<String>,
    pub order_index: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateAssignmentRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub chapter: Option<i64>,
    pub difficulty: Option<String>,
    pub starter_code: Option<String>,
    pub solution_template: Option<String>,
    pub test_cases: Option<String>,
    pub hints: Option<String>,
    pub order_index: Option<i64>,
}

// Submission models
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Submission {
    pub id: i64,
    pub user_id: i64,
    pub assignment_id: i64,
    pub code: String,
    pub status: String,
    pub output: Option<String>,
    pub submitted_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateSubmissionRequest {
    pub code: String,
    pub status: Option<String>,
    pub output: Option<String>,
}

// Progress models
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Progress {
    pub user_id: i64,
    pub assignment_id: i64,
    pub status: String,
    pub last_accessed: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProgressRequest {
    pub status: String,
}

// Progress with assignment info for dashboard
#[derive(Debug, Clone, Serialize)]
pub struct ProgressWithAssignment {
    pub assignment: Assignment,
    pub progress: Option<Progress>,
}

// AI Generation models
#[derive(Debug, Deserialize)]
pub struct GenerateAssignmentRequest {
    pub chapter: i64,
    pub difficulty: String,
    pub topic: String,
}

// Instructor dashboard models
#[derive(Debug, Clone, Serialize)]
pub struct StudentWithProgress {
    pub user: UserInfo,
    pub total_assignments: i64,
    pub completed: i64,
    pub in_progress: i64,
    pub last_activity: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudentDetail {
    pub user: UserInfo,
    pub progress: Vec<ProgressWithAssignment>,
    pub submissions: Vec<Submission>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstructorStats {
    pub total_students: i64,
    pub total_assignments: i64,
    pub total_submissions: i64,
    pub average_completion_rate: f64,
    pub active_students_week: i64,
}
