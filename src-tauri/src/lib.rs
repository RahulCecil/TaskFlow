mod db;
mod models;
mod scorer;

use db::Store;
use models::{QueueResponse, Task, WeightsConfig};
use std::sync::{Mutex, MutexGuard};
use tauri::{Manager, State};

struct AppState(Mutex<Store>);

fn store<'a>(state: &'a State<'_, AppState>) -> Result<MutexGuard<'a, Store>, String> {
    state
        .0
        .lock()
        .map_err(|_| "The task database lock is unavailable".to_string())
}

#[tauri::command]
fn get_queue(state: State<'_, AppState>) -> Result<QueueResponse, String> {
    store(&state)?.queue()
}

#[tauri::command]
fn get_completed_tasks(state: State<'_, AppState>) -> Result<Vec<Task>, String> {
    store(&state)?.completed_tasks()
}

#[tauri::command]
fn delete_completed_task(state: State<'_, AppState>, id: String) -> Result<Vec<Task>, String> {
    store(&state)?.delete_completed(&id)
}

#[tauri::command]
fn add_task(
    state: State<'_, AppState>,
    title: String,
    duration_minutes: i32,
    urgency: i32,
    importance: String,
    deadline: Option<String>,
    comments: String,
    tags: Vec<String>,
) -> Result<QueueResponse, String> {
    store(&state)?.add(title, duration_minutes, urgency, &importance, deadline, comments, tags)
}

#[tauri::command]
fn list_tags(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    store(&state)?.tags()
}

#[tauri::command]
fn complete_task(state: State<'_, AppState>, id: String) -> Result<QueueResponse, String> {
    store(&state)?.change(&id, "complete")
}
#[tauri::command]
fn delete_task(state: State<'_, AppState>, id: String) -> Result<QueueResponse, String> {
    store(&state)?.change(&id, "delete")
}
#[tauri::command]
fn unpin_task(state: State<'_, AppState>, id: String) -> Result<QueueResponse, String> {
    store(&state)?.change(&id, "unpin")
}
#[tauri::command]
fn set_importance(
    state: State<'_, AppState>,
    id: String,
    importance: String,
) -> Result<QueueResponse, String> {
    store(&state)?.set_importance(&id, &importance)
}
#[tauri::command]
fn update_task(
    state: State<'_, AppState>,
    id: String,
    title: String,
    duration_minutes: i32,
    urgency: i32,
    importance: String,
    deadline: Option<String>,
    comments: String,
    tags: Vec<String>,
) -> Result<QueueResponse, String> {
    store(&state)?.update(&id, title, duration_minutes, urgency, &importance, deadline, comments, tags)
}
#[tauri::command]
fn get_task_notes(state: State<'_, AppState>, id: String) -> Result<String, String> {
    store(&state)?.task_notes(&id)
}
#[tauri::command]
fn save_task_notes(state: State<'_, AppState>, id: String, notes: String) -> Result<(), String> {
    store(&state)?.save_task_notes(&id, &notes)
}
#[tauri::command]
fn reorder_task(
    state: State<'_, AppState>,
    id: String,
    new_index: usize,
) -> Result<QueueResponse, String> {
    store(&state)?.reorder(&id, new_index)
}
#[tauri::command]
fn reset_all_pins(state: State<'_, AppState>) -> Result<QueueResponse, String> {
    store(&state)?.reset_pins()
}
#[tauri::command]
fn get_weights(state: State<'_, AppState>) -> Result<WeightsConfig, String> {
    store(&state)?.weights()
}
#[tauri::command]
fn save_weights(
    state: State<'_, AppState>,
    weights: WeightsConfig,
) -> Result<QueueResponse, String> {
    let mut store = store(&state)?;
    store.write_weights(&weights)?;
    store.queue()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(AppState(Mutex::new(
                Store::open(dir).map_err(std::io::Error::other)?,
            )));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_queue,
            get_completed_tasks,
            delete_completed_task,
            add_task,
            list_tags,
            complete_task,
            delete_task,
            reorder_task,
            unpin_task,
            set_importance,
            update_task,
            get_task_notes,
            save_task_notes,
            reset_all_pins,
            get_weights,
            save_weights
        ])
        .run(tauri::generate_context!())
        .expect("error while running TaskFlow");
}
