//! Bot and users: the bot's own profile, user profiles, and user cards.

use super::required;
use crate::client::{require_data, ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{CommunityId, UserId};
use crate::model::{Bot, User, UserCard};
use crate::Client;

impl Client {
    /// Look up the bot's own profile. `GET /bot/v1/me`
    pub fn get_me(&self) -> GetMe {
        GetMe {
            client: self.clone(),
        }
    }

    /// Look up a user's basic profile. `GET /bot/v1/users/{user_id}`
    ///
    /// Including a community also returns the community nickname, roles, and join time.
    /// When the user does not exist, the server returns service code 1009 (shared with a
    /// main-service timeout), which lands in `Unhandled`.
    pub fn get_user(&self) -> GetUser {
        GetUser {
            client: self.clone(),
            user_id: None,
            community_id: None,
        }
    }

    /// Set a user card. `POST /bot/v1/users/{user_id}/cards`
    ///
    /// Each user can have at most 5 cards in each community.
    pub fn set_user_card(&self) -> SetUserCard {
        SetUserCard {
            client: self.clone(),
            user_id: None,
            community_id: None,
            card: None,
            provider_user_id: None,
        }
    }

    /// Delete a user card. `DELETE /bot/v1/users/{user_id}/cards`
    pub fn delete_user_card(&self) -> DeleteUserCard {
        DeleteUserCard {
            client: self.clone(),
            user_id: None,
            community_id: None,
        }
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::get_me`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetMe {
    client: Client,
}

service_error! {
    /// Errors for [`Client::get_me`].
    GetMeError {}
}

impl GetMe {
    /// Send the request.
    pub async fn send(self) -> Result<Bot, SdkError<GetMeError>> {
        let data = self.client.call(ApiRequest::get("/v1/me")).await?;
        require_data(data)
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::get_user`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetUser {
    client: Client,
    user_id: Option<UserId>,
    community_id: Option<CommunityId>,
}

service_error! {
    /// Errors for [`Client::get_user`].
    GetUserError {}
}

impl GetUser {
    /// The user. Required.
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// Which community's point of view to query from.
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// Send the request.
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
    /// Errors for [`Client::set_user_card`].
    SetUserCardError {
        /// The card contents are invalid.
        InvalidCard = 1003 => "the card data is invalid",
        /// The bot or the user is not in the community, or the user already has 5 cards.
        PermissionDenied = 1200 => "the bot or user is not in the community, or the user already has 5 cards",
    }
}

/// Request builder for [`Client::set_user_card`].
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
    /// The user. Required.
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// The community. Required.
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// The card contents. Required.
    pub fn card(mut self, card: UserCard) -> Self {
        self.card = Some(card);
        self
    }

    /// This user's ID on the third-party platform.
    pub fn provider_user_id(mut self, id: impl Into<String>) -> Self {
        self.provider_user_id = Some(id.into());
        self
    }

    /// Send the request.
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
    /// Errors for [`Client::delete_user_card`].
    DeleteUserCardError {
        /// The parameters are invalid.
        InvalidRequest = 1003 => "invalid request",
        /// The bot or the user is not in the community.
        PermissionDenied = 1200 => "the bot or user is not in the community",
    }
}

/// Request builder for [`Client::delete_user_card`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct DeleteUserCard {
    client: Client,
    user_id: Option<UserId>,
    community_id: Option<CommunityId>,
}

impl DeleteUserCard {
    /// The user. Required.
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// The community. Required.
    pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
        self.community_id = Some(community_id.into());
        self
    }

    /// Send the request.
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
