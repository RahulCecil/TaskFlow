export type Importance = "high" | "medium" | "low";

export interface ScoreBreakdown {
  urgency_pts: number;
  duration_pts: number;
  effort_pts: number;
  deadline_pts: number;
  importance_pts: number;
  congestion_adj: number;
  total_score: number;
  is_deadline_critical: boolean;
}

export interface Task {
  id: string;
  title: string;
  duration_minutes: number;
  effort: number;
  urgency: number;
  importance: Importance;
  deadline: string | null;
  comments: string;
  created_at: string;
  status: string;
  is_top3_locked: boolean;
  manual_position: number | null;
  breakdown: ScoreBreakdown | null;
}

export interface WeightsConfig {
  w_urgency: number;
  w_duration: number;
  w_effort: number;
  w_deadline: number;
  w_importance: number;
  congestion_minutes: number;
  critical_buffer_mins: number;
}

export interface QueueResponse {
  tasks: Task[];
  total_count: number;
  total_duration_mins: number;
  total_effort: number;
}
