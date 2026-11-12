//! Bot 与用户：Bot 自身信息、用户信息、用户卡片。

use super::required;
use crate::client::{require_data, ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{CommunityId, UserId};
use crate::model::{Bot, User, UserCard};
use crate::Client;

impl Client {
    /// 查询 Bot 自身信息。`GET /bot/v1/me`
    pub fn get_me(&self) -> GetMe {
        GetMe {
            client: self.clone(),
        }
    }

    /// 查询用户基本信息。`GET /bot/v1/users/{user_id}`
    ///
    /// 带上社区时会额外返回社区昵称、身份组和入群时间。
    /// 用户不存在时服务端返回业务码 1009（与主服务超时共用），落在 `Unhandled` 里。
    pub fn get_user(&self) -> GetUser {
        GetUser {
            client: self.clone(),
            user_id: None,
            community_id: None,
        }
    }

    /// 设置用户卡片。`POST /bot/v1/users/{user_id}/cards`
    ///
    /// 每个用户在每个社区最多 5 张卡片。
    pub fn set_user_card(&self) -> SetUserCard {
        SetUserCard {
            client: self.clone(),
            user_id: None,
            community_id: None,
            card: None,
            provider_user_id: None,
        }
    }

    /// 删除用户卡片。`DELETE /bot/v1/users/{user_id}/cards`
    pub fn delete_user_card(&self) -> DeleteUserCard {
        DeleteUserCard {
            client: self.clone(),
            user_id: None,
            community_id: None,
        }
    }
}

// ---------------------------------------------------------------------------

/// [`Client::get_me`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetMe {
    client: Client,
}

service_error! {
    /// [`Client::get_me`] 的错误。
    GetMeError {}
}

impl GetMe {
    /// 发送请求。
    pub async fn send(self) -> Result<Bot, SdkError<GetMeError>> {
        let data = self.client.call(ApiRequest::get("/v1/me")).await?;
        require_data(data)
    }
}

// ---------------------------------------------------------------------------

/// [`Client::get_user`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetUser {
    client: Client,
    user_id: Option<UserId>,
    community_id: Option<CommunityId>,
}

service_error! {
    /// [`Client::get_user`] 的错误。
    GetUserError {}
}

impl GetUser {
    /// 用户，必填。
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// 在哪个社区的视角下查询。
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<User, SdkError<GetUserError>> {
        let user_id = required(self.user_id, "user_id")?;
        let request = ApiRequest::get(format!("/v1/users/{user_id}"))
            .query_opt("community_id", self.community_id);
        let data = self.client.call(request).await?;
        require_data(data)
    }
}

// ---------------------------------------------------------------------------

service_error! {
    /// [`Client::set_user_card`] 的错误。
    SetUserCardError {
        /// 卡片内容不合法。
        InvalidCard = 1003 => "the card data is invalid",
        /// Bot 或用户不在该社区，或卡片已满 5 张。
        PermissionDenied = 1200 => "the bot or user is not in the community, or the user already has 5 cards",
    }
}

/// [`Client::set_user_card`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct SetUserCard {
    client: Client,
    user_id: Option<UserId>,
    community_id: Option<CommunityId>,
    card: Option<UserCard>,
    provider_user_id: Option<String>,
}

impl SetUserCard {
    /// 用户，必填。
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// 社区，必填。
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// 卡片内容，必填。
    pub fn card(mut self, card: UserCard) -> Self {
        self.card = Some(card);
        self
    }

    /// 该用户在第三方平台上的 ID。
    pub fn provider_user_id(mut self, id: impl Into<String>) -> Self {
        self.provider_user_id = Some(id.into());
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<(), SdkError<SetUserCardError>> {
        let user_id = required(self.user_id, "user_id")?;
        let community_id = required(self.community_id, "community_id")?;
        let card = required(self.card, "card")?;
        let mut body = serde_json::json!({
            "community_id": community_id.to_string(),
            "data": card,
        });
        if let Some(id) = self.provider_user_id {
            body["provider_user_id"] = id.into();
        }
        self.client
            .call::<Ignored, _>(ApiRequest::post(format!("/v1/users/{user_id}/cards")).json(body))
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

service_error! {
    /// [`Client::delete_user_card`] 的错误。
    DeleteUserCardError {
        /// 参数不合法。
        InvalidRequest = 1003 => "invalid request",
        /// Bot 或用户不在该社区。
        PermissionDenied = 1200 => "the bot or user is not in the community",
    }
}

/// [`Client::delete_user_card`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct DeleteUserCard {
    client: Client,
    user_id: Option<UserId>,
    community_id: Option<CommunityId>,
}

impl DeleteUserCard {
    /// 用户，必填。
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// 社区，必填。
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<(), SdkError<DeleteUserCardError>> {
        let user_id = required(self.user_id, "user_id")?;
        let community_id = required(self.community_id, "community_id")?;
        self.client
            .call::<Ignored, _>(
                ApiRequest::delete(format!("/v1/users/{user_id}/cards"))
                    .query("community_id", community_id),
            )
            .await?;
        Ok(())
    }
}
