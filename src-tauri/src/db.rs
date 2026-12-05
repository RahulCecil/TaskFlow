use std::{fs, path::PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::{
    models::{QueueResponse, Task, WeightsConfig, IMPORTANCE_LEVELS},
    scorer::build_ordered_queue,
};

pub struct Store {
    conn: Connection,
    weights_path: PathBuf,
}

impl Store {
    pub fn open(dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Cannot create application data directory: {e}"))?;
        let conn = Connection::open(dir.join("tasks.db")).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS tasks (
            id TEXT PRIMARY KEY, title TEXT NOT NULL,
            duration_minutes INTEGER NOT NULL CHECK(duration_minutes > 0),
            effort INTEGER NOT NULL CHECK(effort BETWEEN 1 AND 10),
            urgency INTEGER NOT NULL CHECK(urgency BETWEEN 1 AND 10),
            importance TEXT NOT NULL DEFAULT 'medium' CHECK(importance IN ('high','medium','low')),
            deadline TEXT NULL, comments TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'active',
            is_top3_locked INTEGER NOT NULL DEFAULT 0, manual_position INTEGER NULL
        );",
        )
        .map_err(|e| e.to_string())?;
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
        let tasks = {
            let mut statement = tx.prepare("SELECT id,title,duration_minutes,effort,urgency,importance,deadline,comments,created_at,status,is_top3_locked,manual_position FROM tasks WHERE status='active'").map_err(|e| e.to_string())?;
            let rows = statement
                .query_map([], |r| {
                    Ok(Task {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        duration_minutes: r.get(2)?,
                        effort: r.get(3)?,
                        urgency: r.get(4)?,
                        importance: r.get(5)?,
                        deadline: r.get(6)?,
                        comments: r.get(7)?,
                        created_at: r.get(8)?,
                        status: r.get(9)?,
                        is_top3_locked: r.get(10)?,
                        manual_position: r.get(11)?,
                        breakdown: None,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };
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
        let total_effort = tasks
            .iter()
            .try_fold(0i32, |sum, t| sum.checked_add(t.effort))
            .ok_or("Total effort exceeds supported range")?;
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
            total_effort,
            tasks,
        })
    }

    pub fn add(
        &mut self,
        title: String,
        duration: i32,
        effort: i32,
        urgency: i32,
        importance: &str,
        deadline: Option<String>,
        comments: String,
    ) -> Result<QueueResponse, String> {
        let title = title.trim();
        if title.is_empty()
            || duration <= 0
            || !(1..=10).contains(&effort)
            || !(1..=10).contains(&urgency)
        {
            return Err(
                "Enter a title, a positive duration, and effort and urgency between 1 and 10."
                    .into(),
            );
        }
        if !IMPORTANCE_LEVELS.contains(&importance) {
            return Err("Importance must be high, medium, or low".into());
        }
        let deadline = deadline
            .map(|d| {
                DateTime::parse_from_rfc3339(&d)
                    .map(|dt| dt.with_timezone(&Utc).to_rfc3339())
                    .map_err(|_| "Invalid deadline".to_string())
            })
            .transpose()?;
        let (total_duration, total_effort): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(duration_minutes), 0), COALESCE(SUM(effort), 0) FROM tasks WHERE status='active'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        if total_duration + i64::from(duration) > i64::from(i32::MAX)
            || total_effort + i64::from(effort) > i64::from(i32::MAX)
        {
            return Err("Queue totals exceed the supported range".into());
        }
        self.conn.execute("INSERT INTO tasks (id,title,duration_minutes,effort,urgency,importance,deadline,comments,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![Uuid::new_v4().to_string(), title, duration, effort, urgency, importance, deadline, comments, Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
        self.queue()
    }

    pub fn change(&mut self, id: &str, action: &str) -> Result<QueueResponse, String> {
        let sql = match action {
            "complete" => "UPDATE tasks SET status='completed',manual_position=NULL,is_top3_locked=0 WHERE id=?1 AND status='active'",
            "delete" => "DELETE FROM tasks WHERE id=?1 AND status='active'",
            "unpin" => "UPDATE tasks SET manual_position=NULL WHERE id=?1 AND status='active'",
            _ => return Err("Unknown task action".into()),
        };
        if self.conn.execute(sql, [id]).map_err(|e| e.to_string())? == 0 {
            return Err("Task not found".into());
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_tasks_pins_and_completion() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        let mut store = Store::open(dir.clone()).unwrap();
        store
            .add("First".into(), 60, 5, 5, "medium", None, "".into())
            .unwrap();
        let queue = store
            .add("Second".into(), 30, 2, 8, "medium", None, "".into())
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
    fn rejects_invalid_input_and_weights() {
        let dir = std::env::temp_dir().join(format!("taskflow-test-{}", Uuid::new_v4()));
        let mut store = Store::open(dir.clone()).unwrap();
        assert!(store.add(" ".into(), 1, 5, 5, "medium", None, "".into()).is_err());
        assert!(store
            .add("Test".into(), 1, 5, 5, "medium", Some("bad date".into()), "".into())
            .is_err());
        let weights = WeightsConfig {
            w_effort: 1.1,
            ..WeightsConfig::default()
        };
        assert!(store.write_weights(&weights).is_err());
        assert_eq!(store.queue().unwrap().total_count, 0);
        store
            .add("Large".into(), i32::MAX, 5, 5, "medium", None, "".into())
            .unwrap();
        assert!(store
            .add("Overflow".into(), 1, 5, 5, "medium", None, "".into())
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
            let queue = store.add(level.into(), 60, 5, 5, level, None, "".into()).unwrap();
            let task = queue.tasks.iter().find(|t| t.title == level).unwrap();
            assert_eq!(task.importance, level);
        }
        assert!(store.add("Invalid".into(), 60, 5, 5, "urgent", None, "".into()).is_err());
        drop(store);
        let mut store = Store::open(dir.clone()).unwrap();
        let queue = store.queue().unwrap();
        assert_eq!(queue.total_count, 3);
        assert_eq!(queue.tasks.iter().map(|t| t.importance.as_str()).collect::<Vec<_>>(), vec!["high", "medium", "low"]);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
}
