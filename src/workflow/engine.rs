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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workflow::model::{StepDefinition, StepType, WorkflowDefinition};
    use chrono::Utc;
    use uuid::Uuid;

    // Builds a minimal valid definition
    fn make_definition(steps: Vec<StepDefinition>) -> WorkflowDefinition {
        WorkflowDefinition {
            id: Uuid::new_v4(),
            name: "Test Workflow".into(),
            version: 1,
            is_active: true,
            steps,
            created_at: Utc::now(),
        }
    }

    // Builds a single step assigned to a specific user
    fn make_step(order: i32, approver: Uuid) -> StepDefinition {
        StepDefinition {
            id: Uuid::new_v4(),
            name: format!("Step {order}"),
            step_order: order,
            step_type: StepType::Approval,
            approver_user: Some(approver),
            approver_role: None,
            is_parallel: false,
        }
    }

    #[test]
    fn test_start_creates_instance_in_progress() {
        let approver = Uuid::new_v4();
        let def = make_definition(vec![make_step(1, approver)]);

        let instance = start_workflow(&def, approver).unwrap();

        assert_eq!(instance.status, WorkflowStatus::InProgress);
        assert_eq!(instance.current_step_order, 1);
        assert_eq!(instance.steps.len(), 1);
    }

    #[test]
    fn test_inactive_definition_cannot_start() {
        let approver = Uuid::new_v4();
        let mut def = make_definition(vec![make_step(1, approver)]);
        def.is_active = false;

        let result = start_workflow(&def, approver);
        assert!(result.is_err());
    }

    #[test]
    fn test_single_step_approval_completes_workflow() {
        let approver = Uuid::new_v4();
        let def = make_definition(vec![make_step(1, approver)]);
        let mut instance = start_workflow(&def, approver).unwrap();

        let step_id = instance.steps[0].id;
        approve_step(&mut instance, &def, approver, step_id, None).unwrap();

        assert_eq!(instance.status, WorkflowStatus::Approved);
    }

    #[test]
    fn test_double_approval_is_rejected() {
        let approver = Uuid::new_v4();
        let def = make_definition(vec![make_step(1, approver)]);
        let mut instance = start_workflow(&def, approver).unwrap();

        let step_id = instance.steps[0].id;

        // First approval completes the workflow
        approve_step(&mut instance, &def, approver, step_id, None).unwrap();

        // Second attempt on a completed workflow must fail
        let result = approve_step(&mut instance, &def, approver, step_id, None);

        assert!(matches!(result, Err(AppError::WorkflowNotInProgress)));
    }

    #[test]
    fn test_wrong_actor_cannot_approve() {
        let approver = Uuid::new_v4();
        let intruder = Uuid::new_v4();
        let def = make_definition(vec![make_step(1, approver)]);
        let mut instance = start_workflow(&def, approver).unwrap();

        let step_id = instance.steps[0].id;
        let result = approve_step(&mut instance, &def, intruder, step_id, None);

        assert!(matches!(result, Err(AppError::NotAssignedToStep)));
    }

    #[test]
    fn test_rejection_ends_workflow() {
        let approver = Uuid::new_v4();
        let def = make_definition(vec![make_step(1, approver), make_step(2, approver)]);
        let mut instance = start_workflow(&def, approver).unwrap();

        let step_id = instance.steps[0].id;
        reject_step(
            &mut instance,
            approver,
            step_id,
            Some("Not good enough".into()),
        )
        .unwrap();

        assert_eq!(instance.status, WorkflowStatus::Rejected);
        // Step 2 never got touched
        assert_eq!(instance.steps[1].status, StepStatus::Pending);
    }

    #[test]
    fn test_sequential_steps_advance_in_order() {
        let approver = Uuid::new_v4();
        let def = make_definition(vec![make_step(1, approver), make_step(2, approver)]);
        let mut instance = start_workflow(&def, approver).unwrap();

        // Approve step 1
        let step1_id = instance
            .steps
            .iter()
            .find(|s| s.step_order == 1)
            .unwrap()
            .id;
        approve_step(&mut instance, &def, approver, step1_id, None).unwrap();

        // After step 1: still in progress, now on step 2
        assert_eq!(instance.status, WorkflowStatus::InProgress);
        assert_eq!(instance.current_step_order, 2);

        // Approve step 2
        let step2_id = instance
            .steps
            .iter()
            .find(|s| s.step_order == 2)
            .unwrap()
            .id;
        approve_step(&mut instance, &def, approver, step2_id, None).unwrap();

        // Now complete
        assert_eq!(instance.status, WorkflowStatus::Approved);
    }

    #[test]
    fn test_parallel_steps_require_all_approvals() {
        let approver_a = Uuid::new_v4();
        let approver_b = Uuid::new_v4();

        // Both steps have step_order = 1 — that makes them parallel
        let step_a = make_step(1, approver_a);
        let step_b = make_step(1, approver_b);

        let def = make_definition(vec![step_a, step_b]);
        let mut instance = start_workflow(&def, approver_a).unwrap();

        let id_a = instance
            .steps
            .iter()
            .find(|s| s.assigned_to == approver_a)
            .unwrap()
            .id;
        let id_b = instance
            .steps
            .iter()
            .find(|s| s.assigned_to == approver_b)
            .unwrap()
            .id;

        // First approval — should NOT complete the workflow
        approve_step(&mut instance, &def, approver_a, id_a, None).unwrap();
        assert_eq!(instance.status, WorkflowStatus::InProgress);

        // Second approval — now both are done, workflow completes
        approve_step(&mut instance, &def, approver_b, id_b, None).unwrap();
        assert_eq!(instance.status, WorkflowStatus::Approved);
    }

    #[test]
    fn test_cancel_workflow() {
        let approver = Uuid::new_v4();
        let def = make_definition(vec![make_step(1, approver)]);
        let mut instance = start_workflow(&def, approver).unwrap();

        cancel_workflow(&mut instance).unwrap();

        assert_eq!(instance.status, WorkflowStatus::Cancelled);
    }

    #[test]
    fn test_cannot_cancel_completed_workflow() {
        let approver = Uuid::new_v4();
        let def = make_definition(vec![make_step(1, approver)]);
        let mut instance = start_workflow(&def, approver).unwrap();

        let step_id = instance.steps[0].id;
        approve_step(&mut instance, &def, approver, step_id, None).unwrap();

        // Already approved — cancel must fail
        let result = cancel_workflow(&mut instance);
        assert!(matches!(result, Err(AppError::InvalidTransition(_))));
    }
}
