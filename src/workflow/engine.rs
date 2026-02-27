use chrono::Utc;
use uuid::Uuid;

use super::model::{
    StepInstance, StepStatus, WorkflowDefinition, WorkflowInstance, WorkflowStatus,
};
use crate::error::AppError;

pub fn start_workflow(
    definition: &WorkflowDefinition,
    initiated_by: Uuid,
) -> Result<WorkflowInstance, AppError> {
    if !definition.is_active {
        return Err(AppError::InvalidTransition(
            "Workflow definition is not active".into(),
        ));
    }

    if definition.steps.is_empty() {
        return Err(AppError::InvalidTransition(
            "Workflow definition must have at least one step".into(),
        ));
    }

    let now = Utc::now();

    let steps: Vec<StepInstance> = definition
        .steps
        .iter()
        .map(|s| StepInstance {
            id: Uuid::new_v4(),
            definition_step_id: s.id,
            step_order: s.step_order,
            status: StepStatus::Pending,
            assigned_to: s.approver_user.unwrap_or(initiated_by),
            acted_at: None,
            comment: None,
        })
        .collect();

    let first_step = definition.steps.iter().map(|s| s.step_order).min().unwrap(); // Safe to unwrap since we checked for empty steps above

    Ok(WorkflowInstance {
        id: Uuid::new_v4(),
        definition_id: definition.id,
        status: WorkflowStatus::InProgress,
        current_step_order: first_step,
        initiated_by,
        created_at: now,
        updated_at: now,
        steps,
    })
}

pub fn approve_step(
    instance: &mut WorkflowInstance,
    definition: &WorkflowDefinition,
    actor_id: Uuid,
    step_instance_id: Uuid,
    comment: Option<String>,
) -> Result<(), AppError> {
    if instance.is_terminal() {
        return Err(AppError::WorkflowNotInProgress);
    }

    let step = instance
        .steps
        .iter_mut()
        .find(|s| s.id == step_instance_id)
        .ok_or(AppError::NotFound("Step instance".into()))?;

    if step.status != StepStatus::Pending {
        return Err(AppError::StepAlreadyActed);
    }

    if step.assigned_to != actor_id {
        return Err(AppError::NotAssignedToStep);
    }

    if step.step_order != instance.current_step_order {
        return Err(AppError::InvalidTransition(
            "This step is not yet active".into(),
        ));
    }

    step.status = StepStatus::Approved;
    step.acted_at = Some(Utc::now());
    step.comment = comment;

    advance_workflow(instance, definition);
    instance.updated_at = Utc::now();

    Ok(())
}

pub fn reject_step(
    instance: &mut WorkflowInstance,
    actor_id: Uuid,
    step_instance_id: Uuid,
    comment: Option<String>,
) -> Result<(), AppError> {
    if instance.is_terminal() {
        return Err(AppError::WorkflowNotInProgress);
    }

    let step = instance
        .steps
        .iter_mut()
        .find(|s| s.id == step_instance_id)
        .ok_or(AppError::NotFound("Step instance".into()))?;

    if step.status != StepStatus::Pending {
        return Err(AppError::StepAlreadyActed);
    }

    if step.assigned_to != actor_id {
        return Err(AppError::NotAssignedToStep);
    }

    if step.step_order != instance.current_step_order {
        return Err(AppError::InvalidTransition(
            "This step is not yet active".into(),
        ));
    }

    step.status = StepStatus::Approved;
    step.acted_at = Some(Utc::now());
    step.comment = comment;

    instance.status = WorkflowStatus::Rejected;
    instance.updated_at = Utc::now();

    Ok(())
}

pub fn cancel_workflow(instance: &mut WorkflowInstance) -> Result<(), AppError> {
    if instance.is_terminal() {
        return Err(AppError::InvalidTransition(
            "Cannot cancel a completed workflow".into(),
        ));
    }

    instance.status = WorkflowStatus::Cancelled;
    instance.updated_at = Utc::now();

    Ok(())
}

fn advance_workflow(instance: &mut WorkflowInstance, definition: &WorkflowDefinition) {
    let current_order = instance.current_step_order;

    // Check if all steps at the current order are approved
    let all_current_approved = instance
        .steps
        .iter()
        .filter(|s| s.step_order == current_order)
        .all(|s| s.status == StepStatus::Approved);

    if !all_current_approved {
        return;
    };

    // Find the next step order
    let next_order = definition
        .steps
        .iter()
        .map(|s| s.step_order)
        .filter(|&o| o > current_order)
        .min();

    match next_order {
        Some(next) => instance.current_step_order = next,
        None => instance.status = WorkflowStatus::Approved,
    }
}
