//! 频道：频道列表、创建与修改链接频道。

use serde::Deserialize;

use super::{invalid, required};
use crate::client::{require_data, ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{ChannelId, CommunityId};
use crate::model::Channel;
use crate::Client;

impl Client {
    /// 查询社区的频道列表。`GET /bot/v1/communities/{community_id}/channels`
    ///
    /// 社区不存在时返回空列表，而不是错误。
    pub fn list_channels(&self) -> ListChannels {
        ListChannels {
            client: self.clone(),
            community_id: None,
        }
    }

    /// 创建链接频道。`POST /bot/v1/communities/{community_id}/channels`
    ///
    /// 只能创建链接频道；Bot 需要「管理频道」权限。
    pub fn create_link_channel(&self) -> CreateLinkChannel {
        CreateLinkChannel {
            client: self.clone(),
            community_id: None,
            name: None,
            link: None,
            parent_id: None,
        }
    }

    /// 修改链接频道的跳转链接。`PATCH /bot/v1/communities/{community_id}/channels/{channel_id}`
    ///
    /// 只能修改链接频道的链接；Bot 需要「管理频道」权限。
    pub fn update_link_channel(&self) -> UpdateLinkChannel {
        UpdateLinkChannel {
            client: self.clone(),
            community_id: None,
            channel_id: None,
            link: None,
        }
    }
}

/// 链接频道名称的长度范围（字符数，去掉首尾空白后）。
const CHANNEL_NAME_CHARS: std::ops::RangeInclusive<usize> = 1..=100;
/// 链接的长度范围（字符数，去掉首尾空白后）。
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

/// [`Client::list_channels`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct ListChannels {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// [`Client::list_channels`] 的错误。
    ListChannelsError {}
}

impl ListChannels {
    /// 社区，必填。
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// 发送请求。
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

/// [`Client::create_link_channel`] 的请求构造器。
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
    /// [`Client::create_link_channel`] 的错误。
    CreateLinkChannelError {
        /// Bot 没有管理频道权限，或不在该社区。
        PermissionDenied = 1200 => "the bot lacks the manage-channels permission or is not in the community",
    }
}

/// 新建的频道。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct CreatedChannel {
    /// 新频道的 ID。
    pub channel_id: ChannelId,
}

impl CreateLinkChannel {
    /// 社区，必填。
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// 频道名称，必填，1–100 个字符。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 跳转链接，必填，1–1024 个字符，只允许 `https://` 或 `teamgaga://`。
    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    /// 放在哪个分类下。分类须属于本社区。
    pub fn parent_id(mut self, parent_id: impl Into<ChannelId>) -> Self {
        self.parent_id = Some(parent_id.into());
        self
    }

    /// 发送请求。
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

/// [`Client::update_link_channel`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UpdateLinkChannel {
    client: Client,
    community_id: Option<CommunityId>,
    channel_id: Option<ChannelId>,
    link: Option<String>,
}

service_error! {
    /// [`Client::update_link_channel`] 的错误。
    UpdateLinkChannelError {
        /// 频道不存在。
        ChannelNotFound = 1002 => "channel not found",
        /// Bot 没有「管理频道」权限，或不在该社区。
        PermissionDenied = 1200 => "the bot lacks the manage-channels permission or is not in the community",
    }
}

impl UpdateLinkChannel {
    /// 社区，必填。
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// 链接频道，必填。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// 新的跳转链接，必填，1–1024 个字符，只允许 `https://` 或 `teamgaga://`。
    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    /// 发送请求。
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
