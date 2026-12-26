use std::sync::Arc;

use contracts::tasks::v1::server::{
    Home as HomeApi, HomeAttentionServerError, HomeCloseFirstStepsServerError, HomeFirstStepsServerError, HomeListNotificationsServerError,
    HomeMarkReadServerError, RequestContext, home_router,
};
use contracts::tasks::v1::types::{
    Accepted, Attention, AttentionItem, AttentionRequest, CloseFirstStepsRequest, FirstSteps as FirstStepsDto, FirstStepsRequest,
    ListNotificationsRequest, MarkRead, Notification as NotificationDto, NotificationList,
};

use crate::App;
use crate::contexts::projects::{invitation_dtos, named};
use crate::contexts::tasks::application::TaskView;
use crate::contexts::tasks::task_dtos;
use crate::http::{failures, id, parse_date, person, timestamp};
use crate::kernel::{Actor, NotificationId, Result};

failures!(
    HomeCloseFirstStepsServerError,
    HomeFirstStepsServerError,
    HomeAttentionServerError,
    HomeListNotificationsServerError,
    HomeMarkReadServerError
);

pub fn router(app: Arc<App>) -> axum::Router {
    home_router(Arc::new(Http { app }))
}

struct Http {
    app: Arc<App>,
}

fn count(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// The user's recent notifications, newest first, with how many are unread.
pub async fn notification_list(app: &App, actor: &Actor) -> Result<NotificationList> {
    let (notifications, unread) = app.home.notifications(actor).await?;
    let people = app
        .people
        .many(notifications.iter().filter_map(|notification| notification.actor))
        .await?;
    Ok(NotificationList {
        notifications: notifications
            .iter()
            .map(|notification| NotificationDto {
                id: notification.id.to_string(),
                kind: notification.kind.clone(),
                title: notification.title.clone(),
                body: notification.body.clone(),
                task_id: Some(notification.task.map(|task| task.to_string())),
                project_id: Some(notification.project.map(|project| project.to_string())),
                actor: Some(
                    notification
                        .actor
                        .and_then(|actor| people.get(&actor))
                        .map(|found| Box::new(person(found))),
                ),
                read: notification.read_at.is_some(),
                created_at: timestamp(notification.created_at),
            })
            .collect(),
        unread: count(unread),
    })
}

impl HomeApi for Http {
    async fn attention(&self, context: RequestContext, request: AttentionRequest) -> Result<Attention, HomeAttentionServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let today = request.today.as_deref().map(|raw| parse_date(raw, "today")).transpose()?;
        let attention = self.app.home.attention(&actor, today).await?;
        let views: Vec<TaskView> = attention.items.iter().map(|(view, _)| view.clone()).collect();
        let tasks = task_dtos(&self.app, &views).await?;
        Ok(Attention {
            items: tasks
                .into_iter()
                .zip(&attention.items)
                .map(|(task, (_, reasons))| AttentionItem {
                    task: Some(Box::new(task)),
                    reasons: reasons.iter().map(|reason| reason.as_str().to_owned()).collect(),
                })
                .collect(),
            invitations: invitation_dtos(&self.app, &named(attention.invitations)).await?,
            unread_notifications: count(attention.unread_notifications),
        })
    }

    async fn list_notifications(
        &self,
        context: RequestContext,
        _request: ListNotificationsRequest,
    ) -> Result<NotificationList, HomeListNotificationsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        Ok(notification_list(&self.app, &actor).await?)
    }

    async fn mark_read(&self, context: RequestContext, request: MarkRead) -> Result<Accepted, HomeMarkReadServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let ids: Vec<NotificationId> = request
            .ids
            .iter()
            .map(|raw| id(raw, NotificationId::parse, "notification"))
            .collect::<Result<_>>()?;
        self.app.home.mark_read(&actor, &ids).await?;
        Ok(Accepted { accepted: true })
    }

    async fn first_steps(&self, context: RequestContext, _request: FirstStepsRequest) -> Result<FirstStepsDto, HomeFirstStepsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let steps = self.app.people.first_steps(&actor).await?;
        Ok(FirstStepsDto {
            app: Some(steps.app),
            connected_at: Some(steps.connected_at.map(timestamp)),
            added_at: Some(steps.added_at.map(timestamp)),
            claimed_at: Some(steps.claimed_at.map(timestamp)),
            claimed_task_id: Some(steps.claimed_task.map(|task| task.to_string())),
            joined: steps.joined,
            closed: steps.closed_at.is_some(),
        })
    }

    async fn close_first_steps(
        &self,
        context: RequestContext,
        _request: CloseFirstStepsRequest,
    ) -> Result<Accepted, HomeCloseFirstStepsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        self.app.people.close_first_steps(&actor).await?;
        Ok(Accepted { accepted: true })
    }
}
