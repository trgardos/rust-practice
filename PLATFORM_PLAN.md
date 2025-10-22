# Rust Learning Platform - Development Plan

## Project Overview
A web-based platform for teaching Rust to undergraduate data science students, featuring:
- Progressive coding challenges (10-20 lines of code)
- In-browser Rust code execution via Playground integration
- Student registration and progress tracking
- Instructor dashboard for monitoring student progress
- Curriculum aligned with The Rust Programming Language Book

## Technology Stack

### Backend
- **Framework**: Axum (modern, ergonomic Rust web framework)
- **Database**: SQLite (simple for development, can migrate to PostgreSQL for production)
- **ORM**: SQLx (async, compile-time checked SQL)
- **Authentication**: JWT tokens with `jsonwebtoken` crate
- **Password Hashing**: argon2 (secure password hashing)

### Frontend
- **Approach**: Server-side rendering with htmx for interactivity
- **Template Engine**: Tera (Jinja2-like templates for Rust)
- **Styling**: Tailwind CSS (utility-first CSS framework)
- **Code Editor**: Monaco Editor (VS Code's editor) or CodeMirror
- **Rationale**: Simpler than React/Vue, no build step, progressive enhancement

### Rust Playground Integration
- **Option 1**: Use Rust Playground API at `https://play.rust-lang.org/execute`
- **Option 2**: Embed Rust Playground iframe with pre-filled code
- **Recommendation**: Start with Option 2 (simpler), add Option 1 for custom execution

### Development Tools
- **Build System**: Cargo
- **Database Migrations**: sqlx-cli
- **Hot Reload**: cargo-watch
- **Testing**: Built-in Rust testing + reqwest for integration tests

## Database Schema

### Users Table
```sql
CREATE TABLE users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    email TEXT UNIQUE NOT NULL,
    username TEXT UNIQUE NOT NULL,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('student', 'instructor')),
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);
```

### Assignments Table
```sql
CREATE TABLE assignments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    chapter INTEGER NOT NULL, -- Corresponds to Rust Book chapter
    difficulty TEXT CHECK(difficulty IN ('beginner', 'intermediate', 'advanced')),
    starter_code TEXT, -- Optional starter code
    solution_template TEXT, -- Expected structure
    test_cases TEXT, -- JSON array of test cases
    hints TEXT, -- JSON array of hints
    order_index INTEGER NOT NULL, -- For ordering within a chapter
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);
```

### Submissions Table
```sql
CREATE TABLE submissions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    assignment_id INTEGER NOT NULL,
    code TEXT NOT NULL,
    status TEXT CHECK(status IN ('incomplete', 'completed', 'attempted')),
    output TEXT, -- Compilation/execution output
    submitted_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (assignment_id) REFERENCES assignments(id)
);
```

### Progress Table
```sql
CREATE TABLE progress (
    user_id INTEGER NOT NULL,
    assignment_id INTEGER NOT NULL,
    status TEXT CHECK(status IN ('not_started', 'in_progress', 'completed')),
    last_accessed DATETIME DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, assignment_id),
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (assignment_id) REFERENCES assignments(id)
);
```

## Development Stages

### Stage 1: Project Setup & Basic Web Server
**Goal**: Get a basic Axum web server running with routing

**Tasks**:
- Initialize Cargo workspace
- Set up Axum with basic routes (/, /health)
- Configure Tera templates
- Create basic HTML layout with Tailwind CSS
- Set up cargo-watch for hot reload

**Deliverable**: Working web server at localhost:3000 with a styled homepage

---

### Stage 2: Database Setup & User Authentication
**Goal**: Implement user registration and login

**Tasks**:
- Set up SQLx with SQLite
- Create database migrations for users table
- Implement registration endpoint with password hashing
- Implement login endpoint with JWT generation
- Create middleware for authentication
- Build registration and login pages

**Deliverable**: Users can register, login, and access protected routes

---

### Stage 3: Assignment Management System
**Goal**: CRUD operations for assignments (instructor only)

**Tasks**:
- Create assignments table migration
- Build instructor dashboard for creating assignments
- Implement assignment CRUD endpoints
- Create assignment listing page for students
- Add role-based access control

**Deliverable**: Instructors can create/edit assignments; students can view them

---

### Stage 4: Code Editor & Rust Playground Integration
**Goal**: Students can write and run code in-browser

**Tasks**:
- Integrate Monaco Editor or CodeMirror into assignment page
- Implement Rust Playground iframe embedding
- Add "Run Code" button that opens code in playground
- Create split-pane interface (instructions | editor | output)
- Pre-fill editor with starter code if provided

**Deliverable**: Students can write code and execute it using Rust Playground

---

### Stage 5: Progress Tracking & Submissions
**Goal**: Track student progress and code submissions

**Tasks**:
- Create submissions and progress tables
- Implement submission endpoint to save student code
- Add "Save Progress" and "Mark Complete" buttons
- Build progress dashboard for students
- Show completion status on assignment list

**Deliverable**: Students can save work and track their progress

---

### Stage 6: Instructor Dashboard & Analytics
**Goal**: Instructors can monitor all student progress

**Tasks**:
- Build instructor dashboard with student list
- Show per-student progress (assignments completed)
- Display recent submissions
- Add ability to view individual student's code
- Create summary statistics (completion rates, active users)

**Deliverable**: Comprehensive instructor view of all student activity

---

### Stage 7: Content Creation & Rust Book Alignment
**Goal**: Populate platform with assignments aligned to Rust Book chapters, with AI-powered content generation

**Tasks**:

**Part A: Anthropic API Integration for Content Generation**
- Add `reqwest` and `serde` dependencies for HTTP client
- Create API client module for Anthropic's API
- Store API key in environment variables (`.env` file)
- Build instructor UI for AI-assisted question generation:
  - Form to specify: chapter, difficulty, topic/concept
  - "Generate Assignment" button that calls Claude API
  - Preview generated content (title, description, starter code, test cases)
  - Edit and save functionality before publishing
- Implement prompt engineering for quality question generation:
  - Request format: 10-20 line code challenges
  - Include clear instructions, expected output
  - Generate appropriate difficulty based on chapter
  - Provide starter code templates when appropriate
- Add model selection (Claude 3.5 Sonnet, Claude 3 Opus, etc.)
- Rate limiting and error handling for API calls
- Save generation history and allow regeneration with different prompts

**Part B: Manual Content Creation & Seed Data**
- Create seed data for assignments covering:
  - Ch 1-3: Variables, functions, basic types
  - Ch 4: Ownership and borrowing
  - Ch 5: Structs
  - Ch 6: Enums and pattern matching
  - Ch 8: Collections (Vec, String, HashMap)
  - Ch 10: Generics and traits
  - Additional chapters as needed
- Write clear instructions for each assignment
- Include starter code and hints
- Test all assignments in Playground

**Part C: Content Management Features**
- Bulk generation: Generate multiple assignments for a chapter at once
- Template system: Save common prompt patterns for reuse
- Version control: Track edits to AI-generated content
- Quality review: Mark assignments as "reviewed" vs "draft"

**Technology Stack**:
- HTTP Client: `reqwest` with async support
- API: Anthropic Messages API (https://api.anthropic.com/v1/messages)
- Models: Claude 3.5 Sonnet (default), Claude 3 Opus (for complex topics)
- Environment: `dotenvy` for `.env` file support

**Example API Integration**:
```rust
// Prompt template for generating assignments
let prompt = format!(
    "Generate a Rust coding challenge for Chapter {}: {}.
    The solution should be 10-20 lines of code.
    Difficulty: {}.
    Format as JSON with: title, description, starter_code, expected_output, hints.",
    chapter, topic, difficulty
);
```

**Security Considerations**:
- API key stored in `.env`, never committed to git
- Only instructors can access generation endpoints
- Validate and sanitize AI-generated code before saving
- Set reasonable rate limits to control API costs

**Deliverable**: 20-30 manually curated assignments + AI-powered generation tool for creating unlimited additional content

---

### Stage 8: Enhanced Features & Polish
**Goal**: Improve UX and add nice-to-have features

**Tasks**:
- Add hint system (progressive hints)
- Implement "Solution" view (instructor can mark reference solutions)
- Add dark mode toggle
- Improve error messages and validation
- Add email notifications for assignment updates
- Create user profile pages
- Add search/filter for assignments

**Deliverable**: Production-ready platform with polished UX

---

## Development Environment Setup

### Prerequisites
```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install SQLx CLI
cargo install sqlx-cli --no-default-features --features sqlite

# Install cargo-watch for hot reload
cargo install cargo-watch

# Install Node.js (for Tailwind CSS)
# Visit https://nodejs.org/ or use a version manager like nvm
```

### Initial Project Structure
```
rust-practice/
├── Cargo.toml              # Workspace manifest
├── backend/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs         # Entry point
│   │   ├── routes/         # Route handlers
│   │   ├── models/         # Database models
│   │   ├── auth/           # Authentication logic
│   │   └── db/             # Database connection
│   └── migrations/         # SQL migrations
├── templates/              # Tera HTML templates
│   ├── base.html
│   ├── index.html
│   ├── login.html
│   └── dashboard.html
├── static/                 # CSS, JS, images
│   ├── css/
│   └── js/
└── README.md
```

### Running the Development Server
```bash
# Set up database
sqlx database create
sqlx migrate run

# Run with hot reload
cargo watch -x run

# Access at http://localhost:3000
```

## Testing Strategy

### Unit Tests
- Test authentication logic (password hashing, JWT generation)
- Test database queries with test fixtures
- Test role-based access control

### Integration Tests
- Test API endpoints with reqwest
- Test complete user flows (register → login → submit code)
- Test instructor dashboard queries

### Manual Testing
- Test Rust Playground integration with various code snippets
- Verify UI responsiveness and accessibility
- Cross-browser testing

## Deployment Considerations (Future)

### Hosting Options
- **Simple**: Fly.io or Railway (good for Rust apps)
- **Traditional**: VPS with Docker
- **Database**: Upgrade to PostgreSQL for production

### Security
- Use HTTPS (Let's Encrypt)
- Set secure JWT secret in environment variables
- Rate limiting on API endpoints
- SQL injection protection (SQLx provides this)

## Timeline Estimate
- **Stage 1**: 2-3 hours
- **Stage 2**: 4-5 hours
- **Stage 3**: 3-4 hours
- **Stage 4**: 4-5 hours
- **Stage 5**: 3-4 hours
- **Stage 6**: 3-4 hours
- **Stage 7**: 8-10 hours (content creation is time-intensive)
- **Stage 8**: 5-6 hours

**Total**: ~32-41 hours of development time

## Next Steps
1. Review this plan and provide feedback
2. Set up development environment
3. Begin with Stage 1: Project Setup & Basic Web Server
4. Iterate through each stage, testing thoroughly before moving on
