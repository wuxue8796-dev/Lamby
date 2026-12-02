-- 2026-11-30：计划版本、每日覆盖与词库采用有版本的独立记录，保留原任务主表。
CREATE TABLE IF NOT EXISTS features(kind TEXT NOT NULL,id TEXT NOT NULL,value TEXT NOT NULL,PRIMARY KEY(kind,id));
PRAGMA user_version=2;
