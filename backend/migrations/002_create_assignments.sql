-- Create assignments table
CREATE TABLE IF NOT EXISTS assignments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    chapter INTEGER NOT NULL,
    difficulty TEXT CHECK(difficulty IN ('beginner', 'intermediate', 'advanced')) DEFAULT 'beginner',
    starter_code TEXT,
    solution_template TEXT,
    test_cases TEXT,
    hints TEXT,
    order_index INTEGER NOT NULL DEFAULT 0,
    created_by INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (created_by) REFERENCES users(id)
);

-- Create indexes for faster queries
CREATE INDEX IF NOT EXISTS idx_assignments_chapter ON assignments(chapter);
CREATE INDEX IF NOT EXISTS idx_assignments_difficulty ON assignments(difficulty);
CREATE INDEX IF NOT EXISTS idx_assignments_order ON assignments(chapter, order_index);
