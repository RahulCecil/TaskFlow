use std::{collections::HashMap, fs, path::PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::{
    models::{QueueResponse, Task, WeightsConfig, IMPORTANCE_LEVELS, MAX_NOTES_LENGTH, MAX_TAGS_PER_TASK, MAX_TAG_LENGTH},
    scorer::build_ordered_queue,
};

const TASKS_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY, title TEXT NOT NULL,
    duration_minutes INTEGER NOT NULL CHECK(duration_minutes > 0),
    urgency INTEGER NOT NULL CHECK(urgency BETWEEN 1 AND 10),
    importance TEXT NOT NULL DEFAULT 'medium' CHECK(importance IN ('high','medium','low')),
    deadline TEXT NULL, comments TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'active',
    is_top3_locked INTEGER NOT NULL DEFAULT 0, manual_position INTEGER NULL
);";

const TAGS_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS task_tags (
    task_id TEXT NOT NULL, tag TEXT NOT NULL, PRIMARY KEY (task_id, tag)
);";

pub struct Store {
    conn: Connection,
    weights_path: PathBuf,
}

impl Store {
    pub fn open(dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Cannot create application data directory: {e}"))?;
        let mut conn = Connection::open(dir.join("tasks.db")).map_err(|e| e.to_string())?;
        conn.execute_batch(TASKS_SCHEMA).map_err(|e| e.to_string())?;
        let has_importance: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('tasks') WHERE name='importance'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if has_importance == 0 {
            conn.execute_batch(
                "ALTER TABLE tasks ADD COLUMN importance TEXT NOT NULL DEFAULT 'medium' CHECK(importance IN ('high','medium','low'));",
            )
            .map_err(|e| e.to_string())?;
        }
        let has_effort: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('tasks') WHERE name='effort'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if has_effort > 0 {
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            tx.execute_batch(
                "ALTER TABLE tasks RENAME TO tasks_legacy;",
            )
            .map_err(|e| e.to_string())?;
            tx.execute_batch(TASKS_SCHEMA).map_err(|e| e.to_string())?;
            tx.execute_batch(
                "INSERT INTO tasks (id,title,duration_minutes,urgency,importance,deadline,comments,created_at,status,is_top3_locked,manual_position)
                 SELECT id,title,duration_minutes,urgency,importance,deadline,comments,created_at,status,is_top3_locked,manual_position FROM tasks_legacy;
                 DROP TABLE tasks_legacy;",
            )
            .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
        }
        conn.execute_batch(TAGS_SCHEMA).map_err(|e| e.to_string())?;
        let has_completed_at: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('tasks') WHERE name='completed_at'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if has_completed_at == 0 {
            conn.execute_batch("ALTER TABLE tasks ADD COLUMN completed_at TEXT NULL;")
                .map_err(|e| e.to_string())?;
        }
        let has_notes: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('tasks') WHERE name='notes'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if has_notes == 0 {
            conn.execute_batch("ALTER TABLE tasks ADD COLUMN notes TEXT NOT NULL DEFAULT '';")
                .map_err(|e| e.to_string())?;
        }
        let store = Self {
            conn,
            weights_path: dir.join("weights.json"),
        };
        if !store.weights_path.exists() {
            store.write_weights(&WeightsConfig::default())?;
        }

        Ok(store)
    }

    pub fn weights(&self) -> Result<WeightsConfig, String> {
        let contents = fs::read_to_string(&self.weights_path)
            .map_err(|e| format!("Cannot read weights: {e}"))?;
        let weights: WeightsConfig =
            serde_json::from_str(&contents).map_err(|e| format!("Invalid weights file: {e}"))?;
        weights.validate()?;
        Ok(weights)
    }

    pub fn write_weights(&self, weights: &WeightsConfig) -> Result<(), String> {
        weights.validate()?;
        let json = serde_json::to_string_pretty(weights).map_err(|e| e.to_string())?;
        fs::write(&self.weights_path, json).map_err(|e| format!("Cannot save weights: {e}"))
    }

    pub fn queue(&mut self) -> Result<QueueResponse, String> {
        let weights = self.weights()?;
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let mut tasks = {
            let mut statement = tx.prepare("SELECT id,title,duration_minutes,urgency,importance,deadline,comments,created_at,status,is_top3_locked,manual_position,completed_at FROM tasks WHERE status='active'").map_err(|e| e.to_string())?;
            let rows = statement
                .query_map([], |r| {
                    Ok(Task {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        duration_minutes: r.get(2)?,
                        urgency: r.get(3)?,
                        importance: r.get(4)?,
                        deadline: r.get(5)?,
                        comments: r.get(6)?,
                        tags: Vec::new(),
                        created_at: r.get(7)?,
                        completed_at: r.get(11)?,
                        status: r.get(8)?,
                        is_top3_locked: r.get(9)?,
                        manual_position: r.get(10)?,
                        breakdown: None,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };
        let mut tags_by_task: HashMap<String, Vec<String>> = HashMap::new();
        {
            let mut statement = tx
                .prepare("SELECT tt.task_id, tt.tag FROM task_tags tt JOIN tasks t ON t.id = tt.task_id WHERE t.status='active' ORDER BY tt.tag")
                .map_err(|e| e.to_string())?;
            let rows = statement
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (task_id, tag) = row.map_err(|e| e.to_string())?;
                tags_by_task.entry(task_id).or_default().push(tag);
            }
        }
        for task in &mut tasks {
            task.tags = tags_by_task.remove(&task.id).unwrap_or_default();
        }
        for task in &tasks {
            if let Some(deadline) = &task.deadline {
                DateTime::parse_from_rfc3339(deadline)
                    .map_err(|_| format!("Task '{}' has an invalid deadline", task.title))?;
            }
        }
        let total_duration_mins = tasks
            .iter()
            .try_fold(0i32, |sum, t| sum.checked_add(t.duration_minutes))
            .ok_or("Total duration exceeds supported range")?;
        let tasks = build_ordered_queue(tasks, &weights, Utc::now());
        for task in &tasks {
            tx.execute(
                "UPDATE tasks SET is_top3_locked=?1 WHERE id=?2",
                params![task.is_top3_locked, task.id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(QueueResponse {
            total_count: tasks.len(),
            total_duration_mins,
            tasks,
        })
    }

    pub fn tags(&self) -> Result<Vec<String>, String> {
        let mut statement = self
            .conn
            .prepare("SELECT DISTINCT tag FROM task_tags ORDER BY tag")
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<String>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn add(
        &mut self,
        title: String,
        duration: i32,
        urgency: i32,
        importance: &str,
        deadline: Option<String>,
        comments: String,
        tags: Vec<String>,
    ) -> Result<QueueResponse, String> {
        let title = title.trim();
        if title.is_empty() || duration <= 0 || !(1..=10).contains(&urgency) {
            return Err("Enter a title, a positive duration, and urgency between 1 and 10.".into());
        }
        if !IMPORTANCE_LEVELS.contains(&importance) {
            return Err("Importance must be high, medium, or low".into());
        }
        let tags = normalize_tags(tags)?;
        let deadline = deadline
            .map(|d| {
                DateTime::parse_from_rfc3339(&d)
                    .map(|dt| dt.with_timezone(&Utc).to_rfc3339())
                    .map_err(|_| "Invalid deadline".to_string())
            })
            .transpose()?;
        let total_duration: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(duration_minutes), 0) FROM tasks WHERE status='active'",
                [],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if total_duration + i64::from(duration) > i64::from(i32::MAX) {
            return Err("Queue totals exceed the supported range".into());
        }
        let id = Uuid::new_v4().to_string();
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("INSERT INTO tasks (id,title,duration_minutes,urgency,importance,deadline,comments,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![id, title, duration, urgency, importance, deadline, comments, Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
        for tag in &tags {
            tx.execute(
                "INSERT INTO task_tags (task_id, tag) VALUES (?1, ?2)",
                params![id, tag],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        self.queue()
    }

    pub fn completed_tasks(&mut self) -> Result<Vec<Task>, String> {
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let mut tasks = {
            let mut statement = tx.prepare("SELECT id,title,duration_minutes,urgency,importance,deadline,comments,created_at,status,is_top3_locked,manual_position,completed_at FROM tasks WHERE status='completed' ORDER BY completed_at IS NULL, completed_at DESC, created_at DESC").map_err(|e| e.to_string())?;
            let rows = statement
                .query_map([], |r| {
                    Ok(Task {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        duration_minutes: r.get(2)?,
                        urgency: r.get(3)?,
                        importance: r.get(4)?,
                        deadline: r.get(5)?,
                        comments: r.get(6)?,
                        tags: Vec::new(),
                        created_at: r.get(7)?,
                        completed_at: r.get(11)?,
                        status: r.get(8)?,
                        is_top3_locked: r.get(9)?,
                        manual_position: r.get(10)?,
                        breakdown: None,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };
        let mut tags_by_task: HashMap<String, Vec<String>> = HashMap::new();
        {
            let mut statement = tx
                .prepare("SELECT tt.task_id, tt.tag FROM task_tags tt JOIN tasks t ON t.id = tt.task_id WHERE t.status='completed' ORDER BY tt.tag")
                .map_err(|e| e.to_string())?;
            let rows = statement
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (task_id, tag) = row.map_err(|e| e.to_string())?;
                tags_by_task.entry(task_id).or_default().push(tag);
            }
        }
        for task in &mut tasks {
            task.tags = tags_by_task.remove(&task.id).unwrap_or_default();
        }
        Ok(tasks)
    }

    pub fn delete_completed(&mut self, id: &str) -> Result<Vec<Task>, String> {
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        if tx
            .execute("DELETE FROM tasks WHERE id=?1 AND status='completed'", [id])
            .map_err(|e| e.to_string())?
            == 0
        {
            return Err("Task not found".into());
        }
        tx.execute("DELETE FROM task_tags WHERE task_id=?1", [id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        self.completed_tasks()
    }

    pub fn change(&mut self, id: &str, action: &str) -> Result<QueueResponse, String> {
        let completed_at = Utc::now().to_rfc3339();
        let (sql, sql_params): (&str, Vec<String>) = match action {
            "complete" => (
                "UPDATE tasks SET status='completed',completed_at=?2,manual_position=NULL,is_top3_locked=0 WHERE id=?1 AND status='active'",
                vec![id.to_string(), completed_at],
            ),
            "delete" => ("DELETE FROM tasks WHERE id=?1 AND status='active'", vec![id.to_string()]),
            "unpin" => ("UPDATE tasks SET manual_position=NULL WHERE id=?1 AND status='active'", vec![id.to_string()]),
            _ => return Err("Unknown task action".into()),
        };
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        if tx.execute(sql, rusqlite::params_from_iter(sql_params.iter())).map_err(|e| e.to_string())? == 0 {
            return Err("Task not found".into());
        }
        if action == "delete" {
            tx.execute("DELETE FROM task_tags WHERE task_id=?1", [id])
                .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        self.queue()
    }

    pub fn set_importance(&mut self, id: &str, importance: &str) -> Result<QueueResponse, String> {
        if !IMPORTANCE_LEVELS.contains(&importance) {
            return Err("Importance must be high, medium, or low".into());
        }
        if self
            .conn
            .execute(
                "UPDATE tasks SET importance=?1 WHERE id=?2 AND status='active'",
                params![importance, id],
            )
            .map_err(|e| e.to_string())?
            == 0
        {
            return Err("Task not found".into());
        }
        self.queue()
    }

    pub fn update(
        &mut self,
        id: &str,
        title: String,
        duration: i32,
        urgency: i32,
        importance: &str,
        deadline: Option<String>,
        comments: String,
        tags: Vec<String>,
    ) -> Result<QueueResponse, String> {
        let title = title.trim();
        if title.is_empty() || duration <= 0 || !(1..=10).contains(&urgency) {
            return Err("Enter a title, a positive duration, and urgency between 1 and 10.".into());
        }
        if !IMPORTANCE_LEVELS.contains(&importance) {
            return Err("Importance must be high, medium, or low".into());
        }
        let tags = normalize_tags(tags)?;
        let deadline = deadline
            .map(|d| {
                DateTime::parse_from_rfc3339(&d)
                    .map(|dt| dt.with_timezone(&Utc).to_rfc3339())
                    .map_err(|_| "Invalid deadline".to_string())
            })
            .transpose()?;
        let other_duration: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(duration_minutes), 0) FROM tasks WHERE status='active' AND id != ?1",
                params![id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if other_duration + i64::from(duration) > i64::from(i32::MAX) {
            return Err("Queue totals exceed the supported range".into());
        }
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let updated = tx
            .execute(
                "UPDATE tasks SET title=?1, duration_minutes=?2, urgency=?3, importance=?4, deadline=?5, comments=?6 WHERE id=?7 AND status='active'",
                params![title, duration, urgency, importance, deadline, comments, id],
            )
            .map_err(|e| e.to_string())?;
        if updated == 0 {
            return Err("Task not found".into());
        }
        tx.execute("DELETE FROM task_tags WHERE task_id=?1", params![id])
            .map_err(|e| e.to_string())?;
        for tag in &tags {
            tx.execute(
                "INSERT INTO task_tags (task_id, tag) VALUES (?1, ?2)",
                params![id, tag],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        self.queue()
    }

    pub fn task_notes(&self, id: &str) -> Result<String, String> {
        self.conn
            .query_row(
                "SELECT notes FROM tasks WHERE id=?1 AND status='active'",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Task not found".into())
    }

    pub fn save_task_notes(&mut self, id: &str, notes: &str) -> Result<(), String> {
        if notes.chars().count() > MAX_NOTES_LENGTH {
            return Err(format!("Notes must be {MAX_NOTES_LENGTH} characters or fewer"));
        }
        if self
            .conn
            .execute(
                "UPDATE tasks SET notes=?1 WHERE id=?2 AND status='active'",
                params![notes, id],
            )
            .map_err(|e| e.to_string())?
            == 0
        {
            return Err("Task not found".into());
        }
        Ok(())
    }

    pub fn reset_pins(&mut self) -> Result<QueueResponse, String> {
        self.conn
            .execute(
                "UPDATE tasks SET manual_position=NULL WHERE status='active'",
                [],
            )
            .map_err(|e| e.to_string())?;
        self.queue()
    }

    pub fn reorder(&mut self, id: &str, new_index: usize) -> Result<QueueResponse, String> {
        let queue = self.queue()?;
        let old_index = queue
            .tasks
            .iter()
            .position(|t| t.id == id)
            .ok_or("Task not found")?;
        if new_index >= queue.total_count {
            return Err("Position is outside the queue".into());
        }
        let old = i32::try_from(old_index + 1).map_err(|e| e.to_string())?;
        let new = i32::try_from(new_index + 1).map_err(|e| e.to_string())?;
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        if new < old {
            tx.execute("UPDATE tasks SET manual_position=manual_position+1 WHERE status='active' AND id<>?1 AND manual_position>=?2 AND manual_position<?3", params![id, new, old]).map_err(|e| e.to_string())?;
        } else if new > old {
            tx.execute("UPDATE tasks SET manual_position=manual_position-1 WHERE status='active' AND id<>?1 AND manual_position>?2 AND manual_position<=?3", params![id, old, new]).map_err(|e| e.to_string())?;
        }
        let exists: Option<String> = tx
            .query_row(
                "SELECT id FROM tasks WHERE id=?1 AND status='active'",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if exists.is_none() {
            return Err("Task not found".into());
        }
        tx.execute(
            "UPDATE tasks SET manual_position=?1,is_top3_locked=?2 WHERE id=?3",
            params![new, new <= 3, id],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        self.queue()
    }
}

fn normalize_tags(tags: Vec<String>) -> Result<Vec<String>, String> {
    let mut normalized: Vec<String> = Vec::new();
    for raw in tags {
        let tag = raw.trim().to_lowercase();
        if tag.is_empty() {
            return Err("Tags cannot be empty".into());
        }
        if tag.chars().count() > MAX_TAG_LENGTH {
            return Err(format!("Tags must be {MAX_TAG_LENGTH} characters or fewer"));
        }
        if !normalized.contains(&tag) {
            normalized.push(tag);
        }
    }
    if normalized.len() > MAX_TAGS_PER_TASK {
        return Err(format!("A task can have up to {MAX_TAGS_PER_TASK} tags"));
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_tasks_pins_and_completion() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        let mut store = Store::open(dir.clone()).unwrap();
        store
            .add("First".into(), 60, 5, "medium", None, "".into(), vec![])
            .unwrap();
        let queue = store
            .add("Second".into(), 30, 8, "medium", None, "".into(), vec![])
            .unwrap();
        let second = queue
            .tasks
            .iter()
            .find(|t| t.title == "Second")
            .unwrap()
            .id
            .clone();
        let queue = store.reorder(&second, 0).unwrap();
        assert_eq!(queue.tasks[0].id, second);
        assert_eq!(queue.tasks[0].manual_position, Some(1));
        drop(store);
        let mut store = Store::open(dir.clone()).unwrap();
        assert_eq!(store.queue().unwrap().tasks[0].id, second);
        assert_eq!(store.change(&second, "complete").unwrap().total_count, 1);
        assert!(store.change(&second, "complete").is_err());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn completed_tasks_record_completion_time_and_list_latest_first() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        let mut store = Store::open(dir.clone()).unwrap();
        store
            .add("Older".into(), 30, 5, "medium", None, "".into(), vec![])
            .unwrap();
        store
            .add("Newer".into(), 30, 5, "medium", None, "".into(), vec![])
            .unwrap();
        let queue = store.queue().unwrap();
        let id_of = |title: &str| queue.tasks.iter().find(|t| t.title == title).unwrap().id.clone();
        let (older, newer) = (id_of("Older"), id_of("Newer"));
        store.change(&older, "complete").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        store.change(&newer, "complete").unwrap();
        let completed = store.completed_tasks().unwrap();
        assert_eq!(completed[0].id, newer);
        assert_eq!(completed[1].id, older);
        assert!(completed.iter().all(|t| t.completed_at.is_some()));
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_invalid_input_and_weights() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        let mut store = Store::open(dir.clone()).unwrap();
        assert!(store.add(" ".into(), 1, 5, "medium", None, "".into(), vec![]).is_err());
        assert!(store
            .add("Test".into(), 1, 5, "medium", Some("bad date".into()), "".into(), vec![])
            .is_err());
        let weights = WeightsConfig {
            w_urgency: 1.1,
            ..WeightsConfig::default()
        };
        assert!(store.write_weights(&weights).is_err());
        assert_eq!(store.queue().unwrap().total_count, 0);
        store
            .add("Large".into(), i32::MAX, 5, "medium", None, "".into(), vec![])
            .unwrap();
        assert!(store
            .add("Overflow".into(), 1, 5, "medium", None, "".into(), vec![])
            .is_err());
        assert_eq!(store.queue().unwrap().total_count, 1);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn add_persists_selected_importance_and_rejects_invalid_values() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        let mut store = Store::open(dir.clone()).unwrap();
        for level in IMPORTANCE_LEVELS {
            let queue = store.add(level.into(), 60, 5, level, None, "".into(), vec![]).unwrap();
            let task = queue.tasks.iter().find(|t| t.title == level).unwrap();
            assert_eq!(task.importance, level);
        }
        assert!(store.add("Invalid".into(), 60, 5, "urgent", None, "".into(), vec![]).is_err());
        drop(store);
        let mut store = Store::open(dir.clone()).unwrap();
        let queue = store.queue().unwrap();
        assert_eq!(queue.total_count, 3);
        assert_eq!(queue.tasks.iter().map(|t| t.importance.as_str()).collect::<Vec<_>>(), vec!["high", "medium", "low"]);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tags_are_normalized_limited_and_removed_with_deleted_tasks() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        let mut store = Store::open(dir.clone()).unwrap();
        let queue = store
            .add("Tagged".into(), 30, 5, "medium", None, "".into(), vec![" Work ".into(), "work".into(), "Health".into()])
            .unwrap();
        assert_eq!(queue.tasks[0].tags, vec!["health", "work"]);
        let id = queue.tasks[0].id.clone();
        let five = vec!["a".into(), "b".into(), "c".into(), "d".into(), "e".into()];
        let six = vec!["a".into(), "b".into(), "c".into(), "d".into(), "e".into(), "f".into()];
        let added = store.add("Five".into(), 30, 5, "medium", None, "".into(), five.clone()).unwrap();
        assert_eq!(added.tasks.iter().find(|t| t.title == "Five").unwrap().tags, five);
        let updated = store.update(&id, "Tagged".into(), 30, 5, "medium", None, "".into(), five.clone()).unwrap();
        assert_eq!(updated.tasks.iter().find(|t| t.id == id).unwrap().tags, five);
        assert!(store
            .add("Too many".into(), 30, 5, "medium", None, "".into(), six.clone())
            .is_err());
        assert!(store.update(&id, "Tagged".into(), 30, 5, "medium", None, "".into(), six).is_err());
        assert_eq!(store.queue().unwrap().tasks.iter().find(|t| t.id == id).unwrap().tags, five);
        assert!(store
            .add("Long".into(), 30, 5, "medium", None, "".into(), vec!["x".repeat(MAX_TAG_LENGTH + 1)])
            .is_err());
        assert_eq!(store.tags().unwrap(), five);
        store.change(&id, "delete").unwrap();
        let remaining = store.queue().unwrap().tasks[0].id.clone();
        store.change(&remaining, "delete").unwrap();
        assert!(store.tags().unwrap().is_empty());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saves_and_reads_task_notes_with_length_limit() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        let mut store = Store::open(dir.clone()).unwrap();
        let queue = store
            .add("Noted".into(), 30, 5, "medium", None, "".into(), vec![])
            .unwrap();
        let id = queue.tasks[0].id.clone();
        assert_eq!(store.task_notes(&id).unwrap(), "");
        store.save_task_notes(&id, "Line one\nLine two").unwrap();
        assert!(store.save_task_notes(&id, &"x".repeat(MAX_NOTES_LENGTH + 1)).is_err());
        assert_eq!(store.task_notes(&id).unwrap(), "Line one\nLine two");
        drop(store);
        let mut store = Store::open(dir.clone()).unwrap();
        assert_eq!(store.task_notes(&id).unwrap(), "Line one\nLine two");
        store.save_task_notes(&id, &"x".repeat(MAX_NOTES_LENGTH)).unwrap();
        assert_eq!(store.task_notes(&id).unwrap().chars().count(), MAX_NOTES_LENGTH);
        assert!(store.task_notes("missing").is_err());
        assert!(store.save_task_notes("missing", "").is_err());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrates_legacy_database_with_effort_column() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let legacy = Connection::open(dir.join("tasks.db")).unwrap();
        legacy
            .execute_batch(
                "CREATE TABLE tasks (
                    id TEXT PRIMARY KEY, title TEXT NOT NULL,
                    duration_minutes INTEGER NOT NULL CHECK(duration_minutes > 0),
                    effort INTEGER NOT NULL CHECK(effort BETWEEN 1 AND 10),
                    urgency INTEGER NOT NULL CHECK(urgency BETWEEN 1 AND 10),
                    importance TEXT NOT NULL DEFAULT 'medium' CHECK(importance IN ('high','medium','low')),
                    deadline TEXT NULL, comments TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'active',
                    is_top3_locked INTEGER NOT NULL DEFAULT 0, manual_position INTEGER NULL
                );
                INSERT INTO tasks (id,title,duration_minutes,effort,urgency,importance,created_at)
                VALUES ('legacy','Old task',45,7,6,'high','2025-01-01T00:00:00Z');",
            )
            .unwrap();
        drop(legacy);
        let mut store = Store::open(dir.clone()).unwrap();
        let queue = store.queue().unwrap();
        assert_eq!(queue.total_count, 1);
        assert_eq!(queue.tasks[0].title, "Old task");
        assert_eq!(queue.tasks[0].urgency, 6);
        assert_eq!(queue.tasks[0].importance, "high");
        assert!(store.add("New".into(), 15, 3, "low", None, "".into(), vec!["fresh".into()]).is_ok());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
}
