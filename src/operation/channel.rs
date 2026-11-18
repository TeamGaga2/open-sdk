//! Channels: the channel list, and creating or updating a link channel.

use serde::Deserialize;

use super::{invalid, required};
use crate::client::{require_data, ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{ChannelId, CommunityId};
use crate::model::Channel;
use crate::Client;

impl Client {
    /// List a community's channels. `GET /bot/v1/communities/{community_id}/channels`
    ///
    /// A community that does not exist returns an empty list, not an error.
    pub fn list_channels(&self) -> ListChannels {
        ListChannels {
            client: self.clone(),
            community_id: None,
        }
    }

    /// Create a link channel. `POST /bot/v1/communities/{community_id}/channels`
    ///
    /// Only link channels can be created. The bot needs the Manage Channels permission.
    pub fn create_link_channel(&self) -> CreateLinkChannel {
        CreateLinkChannel {
            client: self.clone(),
            community_id: None,
            name: None,
            link: None,
            parent_id: None,
        }
    }

    /// Update the destination link of a link channel. `PATCH /bot/v1/communities/{community_id}/channels/{channel_id}`
    ///
    /// Only the link of a link channel can be changed. The bot needs the Manage Channels permission.
    pub fn update_link_channel(&self) -> UpdateLinkChannel {
        UpdateLinkChannel {
            client: self.clone(),
            community_id: None,
            channel_id: None,
            link: None,
        }
    }
}

/// Allowed length of a link-channel name, in characters, after trimming.
const CHANNEL_NAME_CHARS: std::ops::RangeInclusive<usize> = 1..=100;
/// Allowed length of a link, in characters, after trimming.
const CHANNEL_LINK_CHARS: std::ops::RangeInclusive<usize> = 1..=1024;

fn check_link(link: &str) -> Result<String, crate::BuildError> {
    let link = link.trim();
    if !CHANNEL_LINK_CHARS.contains(&link.chars().count()) {
        return Err(invalid("link", "must be 1-1024 characters"));
    }
    if !(link.starts_with("https://") || link.starts_with("teamgaga://")) {
        return Err(invalid("link", "must start with https:// or teamgaga://"));
    }
    Ok(link.to_string())
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::list_channels`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct ListChannels {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// Errors for [`Client::list_channels`].
    ListChannelsError {}
}

impl ListChannels {
    /// The community. Required.
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<Vec<Channel>, SdkError<ListChannelsError>> {
        let community_id = required(self.community_id, "community_id")?;
        let data = self
            .client
            .call(ApiRequest::get(format!(
                "/v1/communities/{community_id}/channels"
            )))
            .await?;
        Ok(data.unwrap_or_default())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::create_link_channel`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct CreateLinkChannel {
    client: Client,
    community_id: Option<CommunityId>,
    name: Option<String>,
    link: Option<String>,
    parent_id: Option<ChannelId>,
}

service_error! {
    /// Errors for [`Client::create_link_channel`].
    CreateLinkChannelError {
        /// The bot lacks the Manage Channels permission, or is not in the community.
        PermissionDenied = 1200 => "the bot lacks the manage-channels permission or is not in the community",
    }
}

/// A newly created channel.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct CreatedChannel {
    /// ID of the new channel.
    pub channel_id: ChannelId,
}

impl CreateLinkChannel {
    /// The community. Required.
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// Channel name. Required, 1-100 characters.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Destination link. Required, 1-1024 characters. Only `https://` or `teamgaga://` is allowed.
    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    /// Which category to place it under. The category must belong to this community.
    pub fn parent_id(mut self, parent_id: impl Into<ChannelId>) -> Self {
        self.parent_id = Some(parent_id.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<CreatedChannel, SdkError<CreateLinkChannelError>> {
        let community_id = required(self.community_id, "community_id")?;
        let name = required(self.name, "name")?;
        let name = name.trim();
        if !CHANNEL_NAME_CHARS.contains(&name.chars().count()) {
            return Err(invalid("name", "must be 1-100 characters").into());
        }
        let link = check_link(&required(self.link, "link")?)?;
        let mut body = serde_json::json!({ "name": name, "link": link });
        if let Some(parent_id) = self.parent_id {
            body["parent_id"] = parent_id.to_string().into();
        }
        let data = self
            .client
            .call(ApiRequest::post(format!("/v1/communities/{community_id}/channels")).json(body))
            .await?;
        require_data(data)
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::update_link_channel`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UpdateLinkChannel {
    client: Client,
    community_id: Option<CommunityId>,
    channel_id: Option<ChannelId>,
    link: Option<String>,
}

service_error! {
    /// Errors for [`Client::update_link_channel`].
    UpdateLinkChannelError {
        /// The channel does not exist.
        ChannelNotFound = 1002 => "channel not found",
        /// The bot lacks the Manage Channels permission, or is not in the community.
        PermissionDenied = 1200 => "the bot lacks the manage-channels permission or is not in the community",
    }
}

impl UpdateLinkChannel {
    /// The community. Required.
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// The link channel. Required.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// The new destination link. Required, 1-1024 characters. Only `https://` or `teamgaga://` is allowed.
    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<(), SdkError<UpdateLinkChannelError>> {
        let community_id = required(self.community_id, "community_id")?;
        let channel_id = required(self.channel_id, "channel_id")?;
        let link = check_link(&required(self.link, "link")?)?;
        self.client
            .call::<Ignored, _>(
                ApiRequest::patch(format!(
                    "/v1/communities/{community_id}/channels/{channel_id}"
                ))
                .json(serde_json::json!({ "link": link })),
            )
            .await?;
        Ok(())
    }
}
