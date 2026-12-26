use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{ACTIVITY_ACTIONS, ActivityLog, User};
use crate::support::clock::StoreClock;

#[laravel::query]
#[derive(Serialize)]
pub struct ActivityLogFilters {
    pub action: Option<String>,
    pub user_id: Option<u64>,
    pub from: Option<Date>,
    #[validate(after_or_equal(from))]
    pub to: Option<Date>,
}

/// Audit trail of sensitive actions, newest first.
pub async fn index(Query(filters): Query<ActivityLogFilters>) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let action = filters
        .action
        .as_deref()
        .map(str::trim)
        .filter(|action| !action.is_empty())
        .map(str::to_owned);

    let start = match filters.from {
        Some(from) => Some(clock.start_of(from)?),
        None => None,
    };
    let end = match filters.to {
        Some(to) => Some(clock.start_of(to.tomorrow()?)?),
        None => None,
    };

    let mut query = ActivityLog::query();

    if let Some(action) = action.clone() {
        query = query.filter(ActivityLog::action.eq(action));
    }

    if let Some(user_id) = filters.user_id {
        query = query.filter(ActivityLog::user_id.eq(user_id));
    }

    if let Some(start) = start {
        query = query.filter(ActivityLog::created_at.ge(start));
    }

    if let Some(end) = end {
        query = query.filter(ActivityLog::created_at.lt(end));
    }

    let logs = query
        .with(ActivityLog::user)
        .order_by(ActivityLog::created_at.desc())
        .order_by(ActivityLog::id.desc())
        .paginate(25)
        .await?
        .with_query_string()
        .map(|log| {
            json!({
                "id": log.id,
                "created_at": clock.stamp(log.created_at),
                "user": log.user.as_ref().map(|user| user.name.clone()),
                "action": log.action,
                "action_label": log.action_label(),
                "description": log.description,
                "subject_type": log.subject_type,
                "subject_id": log.subject_id,
                "ip_address": log.ip_address,
                "properties": log.properties.as_ref().map(|properties| properties.0.clone()),
            })
        });

    let actions: Vec<Value> = ACTIVITY_ACTIONS
        .iter()
        .map(|(value, label)| json!({ "value": value, "label": label }))
        .collect();

    let users: Vec<Value> = User::query()
        .order_by(User::name)
        .get()
        .await?
        .iter()
        .map(|user| json!({ "id": user.id, "name": user.name }))
        .collect();

    Ok(inertia::render(
        "ActivityLogs/Index",
        props! {
            logs,
            actions,
            users,
            filters => json!({
                "action": action,
                "user_id": filters.user_id,
                "from": filters.from.map(|date| date.to_string()),
                "to": filters.to.map(|date| date.to_string()),
            }),
        },
    ))
}
