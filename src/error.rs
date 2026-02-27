use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Invalid workflow transition {0}")]
    InvalidTransition(String),

    #[error("Step has already been acted on")]
    StepAlreadyActed,

    #[error("You are not assigned to this step")]
    NotAssignedToStep,

    #[error("Workflow is not in progress")]
    WorkflowNotInProgress,

    #[error("Not found: {0}")]
    NotFound(String),
}
