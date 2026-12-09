use serde::{Deserialize, Serialize};

fn default_w_importance() -> f64 {
    0.20
}

fn default_w_age() -> f64 {
    0.15
}

fn default_no_deadline_coord() -> f64 {
    0.45
}

fn default_deadline_tau_mins() -> f64 {
    360.0
}

fn default_age_tau_mins() -> f64 {
    4320.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    // Normalized coordinates in [0.0, 1.0] (0.0 = singularity, 1.0 = outer rim)
    pub c_urgency: f64,
    pub c_duration: f64,
    pub c_deadline: f64,
    pub c_importance: f64,
    pub c_age: f64,
    // Weighted axial pulls (w_k * c_k)
    pub pull_urgency: f64,
    pub pull_duration: f64,
    pub pull_deadline: f64,
    pub pull_importance: f64,
    pub pull_age: f64,
    // Euclidean distance to origin (lower = closer to singularity)
    pub radial_distance: f64,
    pub is_congestion_stretched: bool,
    pub is_deadline_critical: bool,
}

pub const IMPORTANCE_LEVELS: [&str; 3] = ["high", "medium", "low"];
pub const MAX_TAGS_PER_TASK: usize = 5;
pub const MAX_TAG_LENGTH: usize = 24;
pub const MAX_NOTES_LENGTH: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub duration_minutes: i32,
    pub urgency: i32,
    pub importance: String,
    pub deadline: Option<String>,
    pub comments: String,
    pub tags: Vec<String>,
    pub created_at: String,
    #[serde(default)]
    pub completed_at: Option<String>,
    pub status: String,
    pub is_top3_locked: bool,
    pub manual_position: Option<i32>,
    #[serde(default)]
    pub breakdown: Option<ScoreBreakdown>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeightsConfig {
    pub w_urgency: f64,
    pub w_duration: f64,
    pub w_deadline: f64,
    #[serde(default = "default_w_importance")]
    pub w_importance: f64,
    #[serde(default = "default_w_age")]
    pub w_age: f64,
    #[serde(default = "default_no_deadline_coord")]
    pub no_deadline_coord: f64,
    #[serde(default = "default_deadline_tau_mins")]
    pub deadline_tau_mins: f64,
    #[serde(default = "default_age_tau_mins")]
    pub age_tau_mins: f64,
    pub congestion_minutes: i32,
    pub critical_buffer_mins: i64,
}

impl Default for WeightsConfig {
    fn default() -> Self {
        Self {
            w_urgency: 0.36,
            w_duration: 0.36,
            w_deadline: 0.42,
            w_importance: default_w_importance(),
            w_age: default_w_age(),
            no_deadline_coord: default_no_deadline_coord(),
            deadline_tau_mins: default_deadline_tau_mins(),
            age_tau_mins: default_age_tau_mins(),
            congestion_minutes: 480,
            critical_buffer_mins: 180,
        }
    }
}

impl WeightsConfig {
    pub fn validate(&self) -> Result<(), String> {
        if [
            self.w_urgency,
            self.w_duration,
            self.w_deadline,
            self.w_importance,
            self.w_age,
            self.no_deadline_coord,
        ]
        .iter()
        .any(|w| !w.is_finite() || !(0.0..=1.0).contains(w))
            || [self.deadline_tau_mins, self.age_tau_mins]
                .iter()
                .any(|t| !t.is_finite() || *t <= 0.0)
            || self.congestion_minutes <= 0
            || self.critical_buffer_mins < 0
        {
            return Err("Weights must be between 0 and 1, time constants must be positive, congestion must be positive, and the critical buffer must not be negative.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct QueueResponse {
    pub tasks: Vec<Task>,
    pub total_count: usize,
    pub total_duration_mins: i32,
}
