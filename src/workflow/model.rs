use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum WorkflowStatus {
    Pending,
    InProgress,
    Approved,
    Rejected,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StepStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StepType {
    Approval,
    Review,
    Automatic,
}

#[derive(Debug, Clone)]
pub struct WorkflowDefinition {
    pub id: Uuid,
    pub name: String,
    pub version: i32,
    pub is_active: bool,
    pub steps: Vec<StepDefinition>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct StepDefinition {
    pub id: Uuid,
    pub name: String,
    pub step_order: i32,
    pub step_type: StepType,
    pub approver_user: Option<Uuid>,
    pub approver_role: Option<String>,
    pub is_parallel: bool,
}

#[derive(Debug, Clone)]
pub struct WorkflowInstance {
    pub id: Uuid,
    pub definition_id: Uuid,
    pub status: WorkflowStatus,
    pub current_step_order: i32,
    pub initiated_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub steps: Vec<StepInstance>,
}

#[derive(Debug, Clone)]
pub struct StepInstance {
    pub id: Uuid,
    pub definition_step_id: Uuid,
    pub step_order: i32,
    pub status: StepStatus,
    pub assigned_to: Uuid,
    pub acted_at: Option<DateTime<Utc>>,
    pub comment: Option<String>,
}

impl WorkflowInstance {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.status,
            WorkflowStatus::Approved | WorkflowStatus::Rejected | WorkflowStatus::Cancelled
        )
    }
}
