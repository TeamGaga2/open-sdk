//! Circles: listing topics and publishing a post.

use super::{ids_json, invalid, required};
use crate::client::{require_data, ApiRequest};
use crate::error::{service_error, BuildError, SdkError};
use crate::id::{ChannelId, RoleId, TopicId, UserId};
use crate::model::{Attachment, CreatedPost, Topic};
use crate::Client;

impl Client {
    /// List the topics of a circle. `GET /bot/v1/circle/topic/{circle_id}`
    ///
    /// The bot needs permission to view the circle.
    pub fn list_topics(&self) -> ListTopics {
        ListTopics {
            client: self.clone(),
            circle_id: None,
            page: None,
            limit: None,
            topic_id: None,
        }
    }

    /// Publish a post in a circle. `POST /bot/v1/circle/post/{circle_id}`
    ///
    /// A post needs a title, a body, and a cover image. The bot needs permission to post in
    /// the circle.
    pub fn create_post(&self) -> CreatePost {
        CreatePost {
            client: self.clone(),
            circle_id: None,
            title: None,
            content: None,
            cover: None,
            topic_id: None,
            mentions: Vec::new(),
            mention_roles: Vec::new(),
            attachments: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::list_topics`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct ListTopics {
    client: Client,
    circle_id: Option<ChannelId>,
    page: Option<u32>,
    limit: Option<u32>,
    topic_id: Option<TopicId>,
}

service_error! {
    /// Errors for [`Client::list_topics`].
    ListTopicsError {
        /// The channel does not exist or is not a circle.
        CircleNotFound = 1002 => "circle not found",
        /// The bot cannot view the circle, or is not in the community.
        PermissionDenied = 1200 => "the bot cannot view the circle or is not in the community",
    }
}

impl ListTopics {
    /// The circle. Required. A circle ID is the ID of a circle channel.
    pub fn circle_id(mut self, circle_id: impl Into<ChannelId>) -> Self {
        self.circle_id = Some(circle_id.into());
        self
    }

    /// Page number, starting at 1.
    pub fn page(mut self, page: u32) -> Self {
        self.page = Some(page);
        self
    }

    /// Entries per page.
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Return only this topic.
    pub fn topic_id(mut self, topic_id: impl Into<TopicId>) -> Self {
        self.topic_id = Some(topic_id.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<Vec<Topic>, SdkError<ListTopicsError>> {
        let circle_id = required(self.circle_id, "circle_id")?;
        let data = self
            .client
            .call(
                ApiRequest::get(format!("/v1/circle/topic/{circle_id}"))
                    .query_opt("page", self.page)
                    .query_opt("size", self.limit)
                    .query_opt("topic_id", self.topic_id),
            )
            .await?;
        Ok(data.unwrap_or_default())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::create_post`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct CreatePost {
    client: Client,
    circle_id: Option<ChannelId>,
    title: Option<String>,
    content: Option<String>,
    cover: Option<Attachment>,
    topic_id: Option<TopicId>,
    mentions: Vec<UserId>,
    mention_roles: Vec<RoleId>,
    attachments: Vec<Attachment>,
}

service_error! {
    /// Errors for [`Client::create_post`].
    CreatePostError {
        /// The channel does not exist or is not a circle.
        CircleNotFound = 1002 => "circle not found",
        /// The title or body did not pass content review.
        ContentRejected = 1011 => "the post did not pass content review",
        /// The bot lacks permission to post in the circle, or is not in the community.
        PermissionDenied = 1200 => "the bot lacks permission to post in the circle or is not in the community",
    }
}

/// The cover and the attachments travel as JSON text inside the JSON body.
fn json_text<T: serde::Serialize>(field: &'static str, value: &T) -> Result<String, BuildError> {
    serde_json::to_string(value).map_err(|err| invalid(field, err.to_string()))
}

impl CreatePost {
    /// The circle. Required. A circle ID is the ID of a circle channel.
    pub fn circle_id(mut self, circle_id: impl Into<ChannelId>) -> Self {
        self.circle_id = Some(circle_id.into());
        self
    }

    /// Title. Required, and must not be blank.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Body. Required.
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Cover image. Required. The cover is not added to the attachments; to show the same
    /// image inside the post, also pass it to [`attachment`](Self::attachment).
    pub fn cover(mut self, cover: Attachment) -> Self {
        self.cover = Some(cover);
        self
    }

    /// File the post under a topic. See [`Client::list_topics`].
    pub fn topic_id(mut self, topic_id: impl Into<TopicId>) -> Self {
        self.topic_id = Some(topic_id.into());
        self
    }

    /// Mention a user. Call it again to mention more.
    pub fn mention(mut self, user_id: impl Into<UserId>) -> Self {
        self.mentions.push(user_id.into());
        self
    }

    /// Mention a role. Call it again to mention more.
    pub fn mention_role(mut self, role_id: impl Into<RoleId>) -> Self {
        self.mention_roles.push(role_id.into());
        self
    }

    /// Append an attachment.
    pub fn attachment(mut self, attachment: Attachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<CreatedPost, SdkError<CreatePostError>> {
        let circle_id = required(self.circle_id, "circle_id")?;
        let title = required(self.title, "title")?;
        if title.trim().is_empty() {
            return Err(invalid("title", "must not be blank").into());
        }
        let content = required(self.content, "content")?;
        let cover = required(self.cover, "cover")?;

        let mut body = serde_json::json!({
            "title": title,
            "content": content,
            "cover": json_text("cover", &cover)?,
        });
        if let Some(topic_id) = self.topic_id {
            body["topic_id"] = topic_id.to_string().into();
        }
        if !self.mentions.is_empty() {
            body["mentions"] = ids_json(&self.mentions);
        }
        if !self.mention_roles.is_empty() {
            body["mention_roles"] = ids_json(&self.mention_roles);
        }
        if !self.attachments.is_empty() {
            body["attachments"] = json_text("attachments", &self.attachments)?.into();
        }

        let data = self
            .client
            .call(ApiRequest::post(format!("/v1/circle/post/{circle_id}")).json(body))
            .await?;
        require_data(data)
    }
}
