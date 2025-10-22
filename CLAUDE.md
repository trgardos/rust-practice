# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This is a web-based Rust learning platform for undergraduate data science students. It features:
- Interactive coding challenges aligned with The Rust Programming Language Book
- In-browser code execution via Rust Playground integration
- Student registration and progress tracking
- Instructor dashboard for monitoring student activity

## Development Commands

### Building and Running
- `cargo build` - Compile the project
- `cargo run` - Build and run the web server
- `cargo watch -x run` - Run with hot reload (requires `cargo install cargo-watch`)
- `cargo test` - Run all tests

### Database Operations (for future stages)
- `sqlx database create` - Create the SQLite database
- `sqlx migrate run` - Run pending migrations
- `sqlx migrate add <name>` - Create a new migration file

### Server Access
- Local server runs at: http://127.0.0.1:3000
- Health check endpoint: http://127.0.0.1:3000/health

## Architecture

### Backend (Axum + SQLite)
The backend uses Axum web framework with:
- **Route handlers**: Defined in `backend/src/main.rs` (will be modularized into `routes/` directory)
- **Database**: SQLite with SQLx for async, compile-time checked queries
- **Templates**: Tera template engine (Jinja2-like syntax) in `templates/`
- **Authentication**: JWT-based auth (to be implemented in Stage 2)

### Frontend (Server-Side Rendering)
- **Template inheritance**: `base.html` provides layout, individual pages extend it
- **Styling**: Tailwind CSS via CDN (consider build step for production)
- **Code editor**: Monaco Editor or CodeMirror (Stage 4)
- **Interactivity**: htmx for dynamic updates without full page reloads

### Database Schema (planned)
- **users**: Student and instructor accounts with role-based access
- **assignments**: Coding challenges with chapter alignment and difficulty
- **submissions**: Student code submissions with status tracking
- **progress**: Per-student, per-assignment completion tracking

## Key Files and Directories

- `backend/src/main.rs` - Entry point, routes, and app state
- `templates/` - HTML templates using Tera syntax
  - `base.html` - Base layout with navigation and footer
  - `index.html` - Homepage extending base template
- `static/` - CSS, JavaScript, and static assets
- `PLATFORM_PLAN.md` - Detailed development roadmap with 8 stages
- `README.md` - Project documentation and setup instructions

## Development Stages

See `PLATFORM_PLAN.md` for complete details. Current progress:

1. ✅ **Stage 1**: Project Setup & Basic Web Server
2. **Stage 2**: Database Setup & User Authentication (next)
3. **Stage 3**: Assignment Management System
4. **Stage 4**: Code Editor & Rust Playground Integration
5. **Stage 5**: Progress Tracking & Submissions
6. **Stage 6**: Instructor Dashboard & Analytics
7. **Stage 7**: Content Creation & Rust Book Alignment
8. **Stage 8**: Enhanced Features & Polish

## Rust Playground Integration

The platform will integrate with Rust Playground in two ways:
1. **Iframe embedding**: Pre-fill student code into playground.rust-lang.org
2. **API calls**: POST to `https://play.rust-lang.org/execute` for custom execution (future)

## Code Conventions

- **Error handling**: Use `Result<T, E>` and proper error types
- **Async**: All handlers are async with Tokio runtime
- **Database queries**: Use SQLx with compile-time verification
- **Templates**: Follow Tera syntax with template inheritance
- **Styling**: Use Tailwind utility classes, avoid custom CSS unless necessary
- **Security**: Validate all inputs, use parameterized queries, hash passwords with argon2

## Important Implementation Notes

- **Authentication**: Implement JWT tokens stored in HTTP-only cookies
- **Role-based access**: Check user role in middleware for instructor-only routes
- **Progress tracking**: Update on code submission AND manual "Mark Complete" action
- **Assignment ordering**: Use `chapter` and `order_index` fields for proper sequencing
- **Code execution**: Initially use iframe, add API integration for better UX later

## Testing Approach

- Unit tests for business logic (auth, database models)
- Integration tests for API endpoints using `reqwest`
- Manual testing for UI and Rust Playground integration
- Test with multiple students and assignments before deploying

## Student Experience Flow

1. Register/login → 2. Browse assignments by chapter → 3. Select assignment → 4. Write code in Monaco editor → 5. Click "Run in Playground" → 6. Test and iterate → 7. Save/submit code → 8. Mark as complete → 9. Track progress on dashboard

## Instructor Experience Flow

1. Login with instructor role → 2. Access instructor dashboard → 3. View student list and progress → 4. Create/edit assignments (manual or AI-generated via Anthropic API) → 5. Review student submissions → 6. Monitor completion statistics

## AI-Powered Content Generation (Stage 7)

The platform integrates with Anthropic's API to allow instructors to generate coding challenges:
- **API**: Anthropic Messages API (`https://api.anthropic.com/v1/messages`)
- **Models**: Claude 3.5 Sonnet (default), Claude 3 Opus for complex topics
- **Setup**: Store `ANTHROPIC_API_KEY` in `.env` file
- **Features**:
  - Generate assignments by specifying chapter, difficulty, and topic
  - Preview and edit AI-generated content before publishing
  - Bulk generation for multiple assignments
  - Template system for common prompt patterns
- **Security**: API key never committed, instructor-only access, rate limiting enabled
