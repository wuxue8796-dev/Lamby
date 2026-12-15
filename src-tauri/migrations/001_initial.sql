-- 2026-11-30：日期与重复规则在后端统一维护，完成日期保留本地日历语义。
CREATE TABLE IF NOT EXISTS tasks (
 id TEXT PRIMARY KEY, title TEXT NOT NULL, planned_date TEXT, important INTEGER NOT NULL,
 note TEXT NOT NULL DEFAULT '', repeat_rule TEXT NOT NULL DEFAULT 'none', rule_id TEXT,
 completed_at TEXT, completed_date TEXT, archived INTEGER NOT NULL DEFAULT 0,
 created_at TEXT NOT NULL, UNIQUE(rule_id, planned_date)
);
CREATE TABLE IF NOT EXISTS rules (
 id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT NOT NULL, important INTEGER NOT NULL,
 repeat_rule TEXT NOT NULL, anchor_date TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS sessions (
 id TEXT PRIMARY KEY, task_id TEXT, kind TEXT NOT NULL, seconds INTEGER NOT NULL,
 recorded_date TEXT NOT NULL, ended_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS drinks (id TEXT PRIMARY KEY, recorded_date TEXT NOT NULL, recorded_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS notes (date TEXT PRIMARY KEY, text TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS state (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS tasks_date ON tasks(planned_date, archived);
CREATE INDEX IF NOT EXISTS sessions_date ON sessions(recorded_date);
-- 2026-12-14：补充 sessions(task_id, kind) 索引，加速 tasks() 聚合统计。
CREATE INDEX IF NOT EXISTS sessions_task_id ON sessions(task_id, kind);
PRAGMA user_version = 1;
