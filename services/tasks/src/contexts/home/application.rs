use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::{NaiveDate, Utc};

pub use super::domain::Reason;
use super::domain::{Facts, reasons, score};
use crate::contexts::feed::application::{Feed, Notification, NotificationKind};
use crate::contexts::people::application::People;
use crate::contexts::projects::application::{Invitation, Project, Projects};
use crate::contexts::tasks::application::{Priority, TaskView, Tasks};
use crate::kernel::{Actor, NotificationId, Permission, Result, TaskId};

pub struct Attention {
    pub items: Vec<(TaskView, Vec<Reason>)>,
    pub invitations: Vec<(Invitation, Project)>,
    pub unread_notifications: i64,
}

pub struct Home {
    tasks: Arc<Tasks>,
    projects: Arc<Projects>,
    people: Arc<People>,
    feed: Arc<Feed>,
    mailer: kit::mail::Mailer,
    app_url: String,
}

impl Home {
    pub const REMINDER_INTERVAL: StdDuration = StdDuration::from_secs(30);

    pub fn new(
        tasks: Arc<Tasks>,
        projects: Arc<Projects>,
        people: Arc<People>,
        feed: Arc<Feed>,
        mailer: kit::mail::Mailer,
        app_url: String,
    ) -> Self {
        Self {
            tasks,
            projects,
            people,
            feed,
            mailer,
            app_url: app_url.trim_end_matches('/').to_owned(),
        }
    }

    pub async fn attention(&self, actor: &Actor, today: Option<NaiveDate>) -> Result<Attention> {
        let now = Utc::now();
        let today = today.unwrap_or_else(|| now.date_naive());
        let unread = self.feed.unread_tasks(actor.user).await?;
        let commented: HashSet<TaskId> = unread
            .iter()
            .filter(|(_, kind)| kind == NotificationKind::Comment.as_str())
            .map(|(task, _)| *task)
            .collect();
        let assigned: HashSet<TaskId> = unread
            .iter()
            .filter(|(_, kind)| kind == NotificationKind::Assigned.as_str())
            .map(|(task, _)| *task)
            .collect();

        let mut items: Vec<(TaskView, Vec<Reason>)> = self
            .tasks
            .owned_open(actor)
            .await?
            .into_iter()
            .filter_map(|view| {
                let task = &view.task;
                let facts = Facts {
                    due_date: task.due_date,
                    urgent: task.priority == Priority::Urgent,
                    high_priority: task.priority == Priority::High,
                    reminded: task.reminded_at.is_some(),
                    // Someone else assigned it, and they haven't read that yet.
                    newly_assigned: assigned.contains(&task.id),
                    unread_comments: commented.contains(&task.id),
                    snoozed: task.is_snoozed(now),
                };
                let found = reasons(&facts, today);
                (!found.is_empty()).then_some((view, found))
            })
            .collect();
        items.sort_by(|(a, a_reasons), (b, b_reasons)| {
            score(b_reasons)
                .cmp(&score(a_reasons))
                .then_with(|| b.task.priority.cmp(&a.task.priority))
                .then_with(|| a.task.due_date.cmp(&b.task.due_date))
        });

        let invitations = if actor.may_everywhere(Permission::ProjectsRead) {
            self.projects.invitations_for(actor).await?
        } else {
            Vec::new()
        };
        let unread_notifications = self.feed.unread_count(actor.user).await?;
        Ok(Attention {
            items,
            invitations,
            unread_notifications,
        })
    }

    pub async fn notifications(&self, actor: &Actor) -> Result<(Vec<Notification>, i64)> {
        self.feed.notifications(actor.user).await
    }

    pub async fn mark_read(&self, actor: &Actor, ids: &[NotificationId]) -> Result<()> {
        self.feed.mark_read(actor.user, ids, Utc::now()).await
    }

    /// Sends the reminders that have come due: a notification, and an email.
    pub async fn send_reminders(&self) -> Result<usize> {
        let now = Utc::now();
        let due = self.tasks.claim_due_reminders(now, 100).await?;
        let mut project_names: HashMap<_, String> = HashMap::new();
        let people = self.people.many(due.iter().map(|task| task.owner())).await?;
        for task in &due {
            let project = match project_names.get(&task.project) {
                Some(name) => name.clone(),
                None => {
                    let name = self.projects.name(task.project).await?;
                    project_names.insert(task.project, name.clone());
                    name
                }
            };
            let title = format!("Reminder: “{}”", task.title);
            let notification = Notification::new(
                task.owner(),
                NotificationKind::Reminder,
                &title,
                &project,
                Some(task.id),
                Some(task.project),
                None,
                now,
            );
            self.feed.notify(vec![notification]).await?;
            let person = &people[&task.owner()];
            if !person.email.is_empty() {
                let mut template = kit::mail::Template::new(task.title.clone()).text(format!("A reminder from {project}."));
                if let Some(date) = task.due_date {
                    template = template.text(format!("It's due {}.", date.format("%A, %B %-d")));
                }
                let message = template
                    .button("Open the task", format!("{}/tasks/{}", self.app_url, task.id))
                    .note("You set this reminder in Overbuilt Tasks.")
                    .message(person.email.clone(), title.clone());
                if let Err(error) = self.mailer.send(message).await {
                    tracing::warn!(%error, task = %task.id, "couldn't email a reminder");
                }
            }
        }
        Ok(due.len())
    }

    /// Sends reminders every `every` until the process ends.
    pub async fn run_reminders(self: Arc<Self>, every: StdDuration) {
        let mut interval = tokio::time::interval(every);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            match self.send_reminders().await {
                Ok(0) => {}
                Ok(sent) => tracing::info!(sent, "sent reminders"),
                Err(error) => tracing::error!(%error, "sending reminders failed"),
            }
        }
    }
}
