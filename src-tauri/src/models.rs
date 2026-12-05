use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub urgency_pts: f64,
    pub duration_pts: f64,
    pub effort_pts: f64,
    pub deadline_pts: f64,
    pub congestion_adj: f64,
    pub total_score: f64,
    pub is_deadline_critical: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub duration_minutes: i32,
    pub effort: i32,
    pub urgency: i32,
    pub deadline: Option<String>,
    pub comments: String,
    pub created_at: String,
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
    pub w_effort: f64,
    pub w_deadline: f64,
    pub congestion_minutes: i32,
    pub critical_buffer_mins: i64,
}

impl Default for WeightsConfig {
    fn default() -> Self {
        Self {
            w_urgency: 0.30,
            w_duration: 0.30,
            w_effort: 0.20,
            w_deadline: 0.20,
            congestion_minutes: 480,
            critical_buffer_mins: 60,
        }
    }
}

impl WeightsConfig {
    pub fn validate(&self) -> Result<(), String> {
        if [
            self.w_urgency,
            self.w_duration,
            self.w_effort,
            self.w_deadline,
        ]
        .iter()
        .any(|w| !w.is_finite() || !(0.0..=1.0).contains(w))
            || self.congestion_minutes <= 0
            || self.critical_buffer_mins < 0
        {
            return Err("Weights must be between 0 and 1, congestion must be positive, and the critical buffer must not be negative.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct QueueResponse {
    pub tasks: Vec<Task>,
    pub total_count: usize,
    pub total_duration_mins: i32,
    pub total_effort: i32,
}
