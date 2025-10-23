# Rust Learning Platform

A web-based platform for teaching Rust programming to undergraduate data science students.

## Features

- **Interactive Coding Challenges**: Write and test Rust code directly in the browser
- **Progress Tracking**: Save work and monitor learning progress
- **Instructor Dashboard**: Monitor student progress and submissions
- **Rust Playground Integration**: Run code without local installation
- **Curriculum Aligned**: Follows The Rust Programming Language Book

## Development Setup

### Prerequisites

- Rust (1.70+): Install from [rustup.rs](https://rustup.rs/)
- SQLx CLI (for database migrations):
  ```bash
  cargo install sqlx-cli --no-default-features --features sqlite
  ```
- cargo-watch (for hot reload):
  ```bash
  cargo install cargo-watch
  ```

### Running the Development Server

```bash
# Build and run
cd backend
cargo run

# Or with hot reload
cd backend
cargo watch -x run
```

The server will start at http://127.0.0.1:3000

### Project Structure

```
rust-practice/
├── backend/              # Axum web server
│   ├── src/
│   │   ├── main.rs      # Entry point
│   │   ├── routes/      # Route handlers (future)
│   │   ├── models/      # Database models (future)
│   │   └── auth/        # Authentication (future)
│   └── Cargo.toml
├── templates/           # Tera HTML templates
├── static/             # CSS, JS, assets
└── PLATFORM_PLAN.md    # Detailed development plan
```

## Development Stages

See [PLATFORM_PLAN.md](PLATFORM_PLAN.md) for the complete development roadmap.

- [x] **Stage 1**: Project Setup & Basic Web Server ✓
- [ ] **Stage 2**: Database Setup & User Authentication
- [ ] **Stage 3**: Assignment Management System
- [ ] **Stage 4**: Code Editor & Rust Playground Integration
- [ ] **Stage 5**: Progress Tracking & Submissions
- [ ] **Stage 6**: Instructor Dashboard & Analytics
- [ ] **Stage 7**: Content Creation & Rust Book Alignment
- [ ] **Stage 8**: Enhanced Features & Polish

## API Endpoints

### Current
- `GET /` - Homepage
- `GET /health` - Health check

### Coming Soon
- `POST /api/auth/register` - User registration
- `POST /api/auth/login` - User login
- `GET /api/assignments` - List assignments
- `POST /api/submissions` - Submit code

## Tech Stack

- **Backend**: Axum (Rust web framework)
- **Database**: SQLite (SQLx ORM)
- **Frontend**: Server-side rendering with Tera templates
- **Styling**: Tailwind CSS
- **Code Editor**: Monaco Editor (VS Code)
- **Authentication**: JWT tokens

## License

Educational use for DS210 course.
