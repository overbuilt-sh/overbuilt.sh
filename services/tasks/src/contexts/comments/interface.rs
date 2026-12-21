use std::sync::Arc;

use contracts::tasks::v1::server::{
    Comments as CommentsApi, CommentsAddCommentServerError, CommentsDeleteCommentServerError, CommentsEditCommentServerError,
    CommentsListCommentsServerError, CommentsProjectActivityServerError, CommentsTaskActivityServerError, RequestContext, comments_router,
};
use contracts::tasks::v1::types::{
    Accepted, Activity as ActivityDto, ActivityList, AddComment, Comment as CommentDto, CommentId as CommentIdRequest, CommentList,
    EditComment, ProjectId as ProjectIdRequest, TaskId as TaskIdRequest,
};

use super::application::Comment;
use crate::App;
use crate::contexts::feed::application::Logged;
use crate::contexts::people::application::Person;
use crate::contexts::tasks::task_id;
use crate::http::{failures, id, person, timestamp};
use crate::kernel::{CommentId, ProjectId, Result};

failures!(
    CommentsListCommentsServerError,
    CommentsAddCommentServerError,
    CommentsEditCommentServerError,
    CommentsDeleteCommentServerError,
    CommentsTaskActivityServerError,
    CommentsProjectActivityServerError,
);

pub fn router(app: Arc<App>) -> axum::Router {
    comments_router(Arc::new(Http { app }))
}

struct Http {
    app: Arc<App>,
}

pub fn comment_dto(comment: &Comment, author: &Person) -> CommentDto {
    CommentDto {
        id: comment.id.to_string(),
        task_id: comment.task.to_string(),
        author: Some(Box::new(person(author))),
        body: comment.body.clone(),
        created_at: timestamp(comment.created_at),
        edited_at: Some(comment.edited_at.map(timestamp)),
    }
}

pub async fn comment_dtos(app: &App, comments: &[Comment]) -> Result<Vec<CommentDto>> {
    let people = app.people.many(comments.iter().map(|comment| comment.author)).await?;
    Ok(comments
        .iter()
        .map(|comment| comment_dto(comment, &people[&comment.author]))
        .collect())
}

pub async fn activity_dtos(app: &App, entries: &[Logged]) -> Result<Vec<ActivityDto>> {
    let people = app.people.many(entries.iter().map(|entry| entry.actor)).await?;
    Ok(entries
        .iter()
        .map(|entry| ActivityDto {
            id: entry.id.to_string(),
            project_id: entry.project.to_string(),
            task_id: Some(entry.task.map(|task| task.to_string())),
            actor: Some(Box::new(person(&people[&entry.actor]))),
            kind: entry.kind.clone(),
            summary: entry.summary.clone(),
            created_at: timestamp(entry.at),
        })
        .collect())
}

fn comment_id(raw: &str) -> Result<CommentId> {
    id(raw, CommentId::parse, "comment")
}

impl CommentsApi for Http {
    async fn list_comments(&self, context: RequestContext, request: TaskIdRequest) -> Result<CommentList, CommentsListCommentsServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let comments = self.app.comments.list(&actor, task_id(&request.id)?).await?;
        Ok(CommentList {
            comments: comment_dtos(&self.app, &comments).await?,
        })
    }

    async fn add_comment(&self, context: RequestContext, request: AddComment) -> Result<CommentDto, CommentsAddCommentServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let comment = self.app.comments.add(&actor, task_id(&request.id)?, &request.body).await?;
        Ok(comment_dtos(&self.app, &[comment]).await?.remove(0))
    }

    async fn edit_comment(&self, context: RequestContext, request: EditComment) -> Result<CommentDto, CommentsEditCommentServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let comment = self.app.comments.edit(&actor, comment_id(&request.id)?, &request.body).await?;
        Ok(comment_dtos(&self.app, &[comment]).await?.remove(0))
    }

    async fn delete_comment(
        &self,
        context: RequestContext,
        request: CommentIdRequest,
    ) -> Result<Accepted, CommentsDeleteCommentServerError> {
        let actor = self.app.actor(&context.headers).await?;
        self.app.comments.delete(&actor, comment_id(&request.id)?).await?;
        Ok(Accepted { accepted: true })
    }

    async fn task_activity(
        &self,
        context: RequestContext,
        request: TaskIdRequest,
    ) -> Result<ActivityList, CommentsTaskActivityServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let entries = self.app.comments.task_activity(&actor, task_id(&request.id)?).await?;
        Ok(ActivityList {
            activity: activity_dtos(&self.app, &entries).await?,
        })
    }

    async fn project_activity(
        &self,
        context: RequestContext,
        request: ProjectIdRequest,
    ) -> Result<ActivityList, CommentsProjectActivityServerError> {
        let actor = self.app.actor(&context.headers).await?;
        let project = id(&request.id, ProjectId::parse, "project")?;
        let entries = self.app.comments.project_activity(&actor, project).await?;
        Ok(ActivityList {
            activity: activity_dtos(&self.app, &entries).await?,
        })
    }
}
