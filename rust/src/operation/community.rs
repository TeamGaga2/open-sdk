//! Communities and members: community info, member count, owner, member lists, roles, mute, unban, and invite codes.

use std::time::Duration;

use super::{ids_json, invalid, required};
use crate::client::{require_data, ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{ChannelId, CommunityId, RoleId, UserId};
use crate::model::{Community, InviteCodeStatus, Role, User};
use crate::Client;

impl Client {
    /// Look up basic community information. `GET /bot/v1/communities/{community_id}`
    ///
    /// When the community does not exist, the server returns a generic failure (service code 0), which lands in `Unhandled`.
    pub fn get_community(&self) -> GetCommunity {
        GetCommunity {
            client: self.clone(),
            community_id: None,
        }
    }

    /// Look up the community member count. `GET /bot/v1/communities/{community_id}/members/count`
    ///
    /// A community that does not exist returns 0, not an error.
    pub fn get_member_count(&self) -> GetMemberCount {
        GetMemberCount {
            client: self.clone(),
            community_id: None,
        }
    }

    /// Look up the community owner. `GET /bot/v1/communities/{community_id}/owner`
    ///
    /// When the community does not exist, the server returns service code 1004 (treated as a database error), which lands in `Unhandled`.
    pub fn get_community_owner(&self) -> GetCommunityOwner {
        GetCommunityOwner {
            client: self.clone(),
            community_id: None,
        }
    }

    /// Community member list, one page at a time. `GET /bot/v1/communities/{community_id}/members`
    ///
    /// Page by number, starting at 1. **A page shorter than the page size is the last page.**
    /// Order is unstable. If members join or leave while you page, results can repeat or skip people.
    pub fn list_members(&self) -> ListMembers {
        ListMembers {
            client: self.clone(),
            community_id: None,
            page: None,
            limit: None,
            keyword: None,
        }
    }

    /// List a community's roles. `GET /bot/v1/communities/{community_id}/roles`
    ///
    /// A community that does not exist returns only the default roles.
    pub fn list_roles(&self) -> ListRoles {
        ListRoles {
            client: self.clone(),
            community_id: None,
        }
    }

    /// Members of a role, one page at a time.
    /// `GET /bot/v1/communities/{community_id}/roles/{role_id}/members`
    ///
    /// Page by cursor: pass the last member ID of the previous page to [`after`](ListRoleMembers::after).
    /// **Stop only on an empty page.** The server filters some users, so a short page does not mean you are done.
    /// A page holds at most 50 entries. With a keyword search, paging parameters are ignored and the first 20 matches are returned.
    pub fn list_role_members(&self) -> ListRoleMembers {
        ListRoleMembers {
            client: self.clone(),
            community_id: None,
            role_id: None,
            after: None,
            limit: None,
            keyword: None,
        }
    }

    /// Change a member's roles. One call can add and remove at the same time. `PATCH /bot/v1/communities/{community_id}/roles`
    ///
    /// The bot needs the Manage Roles permission.
    pub fn update_member_roles(&self) -> UpdateMemberRoles {
        UpdateMemberRoles {
            client: self.clone(),
            community_id: None,
            member_id: None,
            add: Vec::new(),
            remove: Vec::new(),
        }
    }

    /// Unban a member. `DELETE /bot/v1/communities/{community_id}/ban`
    pub fn unban_member(&self) -> UnbanMember {
        UnbanMember {
            client: self.clone(),
            community_id: None,
            user_id: None,
        }
    }

    /// Mute a member. `POST /bot/v1/communities/{community_id}/members/{user_id}/mute`
    pub fn mute_member(&self) -> MuteMember {
        MuteMember {
            client: self.clone(),
            community_id: None,
            user_id: None,
            duration: None,
            channel_id: None,
        }
    }

    /// Remove a mute. `DELETE /bot/v1/communities/{community_id}/members/{user_id}/mute`
    pub fn unmute_member(&self) -> UnmuteMember {
        UnmuteMember {
            client: self.clone(),
            community_id: None,
            user_id: None,
        }
    }

    /// Look up an invite code's state. `GET /bot/v1/invite-codes/{code}`
    pub fn get_invite_code_status(&self) -> GetInviteCodeStatus {
        GetInviteCodeStatus {
            client: self.clone(),
            code: None,
        }
    }
}

macro_rules! community_id_setter {
    () => {
        /// The community. Required.
        pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
            self.community_id = Some(community_id.into());
            self
        }
    };
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::get_community`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetCommunity {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// Errors for [`Client::get_community`].
    GetCommunityError {}
}

impl GetCommunity {
    community_id_setter!();

    /// Send the request.
    pub async fn send(self) -> Result<Community, SdkError<GetCommunityError>> {
        let community_id = required(self.community_id, "community_id")?;
        let data = self
            .client
            .call(ApiRequest::get(format!("/v1/communities/{community_id}")))
            .await?;
        require_data(data)
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::get_member_count`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetMemberCount {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// Errors for [`Client::get_member_count`].
    GetMemberCountError {}
}

impl GetMemberCount {
    community_id_setter!();

    /// Send the request.
    pub async fn send(self) -> Result<u64, SdkError<GetMemberCountError>> {
        let community_id = required(self.community_id, "community_id")?;
        let data: Option<i64> = self
            .client
            .call(ApiRequest::get(format!(
                "/v1/communities/{community_id}/members/count"
            )))
            .await?;
        Ok(data.unwrap_or_default().max(0) as u64)
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::get_community_owner`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetCommunityOwner {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// Errors for [`Client::get_community_owner`].
    GetCommunityOwnerError {}
}

impl GetCommunityOwner {
    community_id_setter!();

    /// Send the request and return the community owner's user ID.
    pub async fn send(self) -> Result<UserId, SdkError<GetCommunityOwnerError>> {
        let community_id = required(self.community_id, "community_id")?;
        let data = self
            .client
            .call(ApiRequest::get(format!(
                "/v1/communities/{community_id}/owner"
            )))
            .await?;
        require_data(data)
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::list_members`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct ListMembers {
    client: Client,
    community_id: Option<CommunityId>,
    page: Option<u32>,
    limit: Option<u32>,
    keyword: Option<String>,
}

service_error! {
    /// Errors for [`Client::list_members`].
    ListMembersError {
        /// Member search failed, or the page is out of range.
        SearchUnavailable = 1010 => "member search failed or the page is out of range",
    }
}

impl ListMembers {
    community_id_setter!();

    /// Page number, starting at 1. Defaults to 1.
    pub fn page(mut self, page: u32) -> Self {
        self.page = Some(page);
        self
    }

    /// Page size. Defaults to 20.
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Search members by keyword.
    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keyword = Some(keyword.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<Vec<User>, SdkError<ListMembersError>> {
        let community_id = required(self.community_id, "community_id")?;
        if self.page == Some(0) {
            return Err(invalid("page", "pages start at 1").into());
        }
        let request = ApiRequest::get(format!("/v1/communities/{community_id}/members"))
            .query_opt("limit", self.limit)
            .query_opt("after", self.page)
            .query_opt("keyword", self.keyword);
        let data = self.client.call(request).await?;
        Ok(data.unwrap_or_default())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::list_roles`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct ListRoles {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// Errors for [`Client::list_roles`].
    ListRolesError {}
}

impl ListRoles {
    community_id_setter!();

    /// Send the request.
    pub async fn send(self) -> Result<Vec<Role>, SdkError<ListRolesError>> {
        let community_id = required(self.community_id, "community_id")?;
        let data = self
            .client
            .call(ApiRequest::get(format!(
                "/v1/communities/{community_id}/roles"
            )))
            .await?;
        Ok(data.unwrap_or_default())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::list_role_members`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct ListRoleMembers {
    client: Client,
    community_id: Option<CommunityId>,
    role_id: Option<RoleId>,
    after: Option<UserId>,
    limit: Option<u32>,
    keyword: Option<String>,
}

service_error! {
    /// Errors for [`Client::list_role_members`].
    ListRoleMembersError {}
}

/// Maximum page size for a role member list.
pub const MAX_ROLE_MEMBERS_PAGE: u32 = 50;

impl ListRoleMembers {
    community_id_setter!();

    /// The role. Required.
    pub fn role_id(mut self, role_id: impl Into<RoleId>) -> Self {
        self.role_id = Some(role_id.into());
        self
    }

    /// Cursor: the last member ID of the previous page. Omit it for the first page.
    pub fn after(mut self, user_id: impl Into<UserId>) -> Self {
        self.after = Some(user_id.into());
        self
    }

    /// Page size. Defaults to 20, at most [`MAX_ROLE_MEMBERS_PAGE`].
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Search by keyword. With a keyword, paging parameters are ignored and the first 20 matches are returned.
    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keyword = Some(keyword.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<Vec<User>, SdkError<ListRoleMembersError>> {
        let community_id = required(self.community_id, "community_id")?;
        let role_id = required(self.role_id, "role_id")?;
        if self.limit.is_some_and(|l| l > MAX_ROLE_MEMBERS_PAGE) {
            return Err(invalid("limit", format!("at most {MAX_ROLE_MEMBERS_PAGE}")).into());
        }
        let request = ApiRequest::get(format!(
            "/v1/communities/{community_id}/roles/{role_id}/members"
        ))
        .query_opt("limit", self.limit)
        .query_opt("after", self.after)
        .query_opt("keyword", self.keyword);
        let data = self.client.call(request).await?;
        Ok(data.unwrap_or_default())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::update_member_roles`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UpdateMemberRoles {
    client: Client,
    community_id: Option<CommunityId>,
    member_id: Option<UserId>,
    add: Vec<RoleId>,
    remove: Vec<RoleId>,
}

service_error! {
    /// Errors for [`Client::update_member_roles`].
    UpdateMemberRolesError {
        /// The bot lacks the Manage Roles permission, or is not in the community.
        PermissionDenied = 1200 => "the bot lacks the manage-roles permission or is not in the community",
    }
}

impl UpdateMemberRoles {
    community_id_setter!();

    /// The member. Required.
    pub fn member_id(mut self, member_id: impl Into<UserId>) -> Self {
        self.member_id = Some(member_id.into());
        self
    }

    /// Append a role to add.
    pub fn add_role(mut self, role_id: impl Into<RoleId>) -> Self {
        self.add.push(role_id.into());
        self
    }

    /// Append a role to remove.
    pub fn remove_role(mut self, role_id: impl Into<RoleId>) -> Self {
        self.remove.push(role_id.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<(), SdkError<UpdateMemberRolesError>> {
        let community_id = required(self.community_id, "community_id")?;
        let member_id = required(self.member_id, "member_id")?;
        if self.add.is_empty() && self.remove.is_empty() {
            return Err(invalid("add_role", "add or remove at least one role").into());
        }
        let mut body = serde_json::json!({ "member_id": member_id.to_string() });
        if !self.add.is_empty() {
            body["add_role_ids"] = ids_json(&self.add);
        }
        if !self.remove.is_empty() {
            body["del_role_ids"] = ids_json(&self.remove);
        }
        self.client
            .call::<Ignored, _>(
                ApiRequest::patch(format!("/v1/communities/{community_id}/roles")).json(body),
            )
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::unban_member`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UnbanMember {
    client: Client,
    community_id: Option<CommunityId>,
    user_id: Option<UserId>,
}

service_error! {
    /// Errors for [`Client::unban_member`].
    UnbanMemberError {}
}

impl UnbanMember {
    community_id_setter!();

    /// The user to unban. Required.
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<(), SdkError<UnbanMemberError>> {
        let community_id = required(self.community_id, "community_id")?;
        let user_id = required(self.user_id, "user_id")?;
        self.client
            .call::<Ignored, _>(
                ApiRequest::delete(format!("/v1/communities/{community_id}/ban"))
                    .query("user_id", user_id),
            )
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::mute_member`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct MuteMember {
    client: Client,
    community_id: Option<CommunityId>,
    user_id: Option<UserId>,
    duration: Option<Duration>,
    channel_id: Option<ChannelId>,
}

service_error! {
    /// Errors for [`Client::mute_member`].
    MuteMemberError {
        /// The bot lacks the mute-members permission, or is not in the community.
        PermissionDenied = 1200 => "the bot lacks the mute-members permission or is not in the community",
    }
}

impl MuteMember {
    community_id_setter!();

    /// The member to mute. Required.
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// How long to mute. Required. Precision is one second.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Mute in one channel only. Omit it to mute across the whole community.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<(), SdkError<MuteMemberError>> {
        let community_id = required(self.community_id, "community_id")?;
        let user_id = required(self.user_id, "user_id")?;
        let duration = required(self.duration, "duration")?;
        // The server stores current time plus duration as i32, so a duration that is too long overflows.
        let seconds = i32::try_from(duration.as_secs())
            .ok()
            .filter(|s| *s > 0 && *s <= MAX_MUTE_SECS)
            .ok_or_else(|| invalid("duration", "must be between 1 second and 10 years"))?;
        let mut body = serde_json::json!({ "mute_time": seconds });
        if let Some(channel_id) = self.channel_id {
            body["channel_id"] = channel_id.to_string().into();
        }
        self.client
            .call::<Ignored, _>(
                ApiRequest::post(format!(
                    "/v1/communities/{community_id}/members/{user_id}/mute"
                ))
                .json(body),
            )
            .await?;
        Ok(())
    }
}

/// Upper bound on a mute: 10 years.
const MAX_MUTE_SECS: i32 = 10 * 365 * 24 * 3600;

// ---------------------------------------------------------------------------

/// Request builder for [`Client::unmute_member`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UnmuteMember {
    client: Client,
    community_id: Option<CommunityId>,
    user_id: Option<UserId>,
}

service_error! {
    /// Errors for [`Client::unmute_member`].
    UnmuteMemberError {
        /// The bot lacks the mute-members permission, or is not in the community.
        PermissionDenied = 1200 => "the bot lacks the mute-members permission or is not in the community",
    }
}

impl UnmuteMember {
    community_id_setter!();

    /// The member to unmute. Required.
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<(), SdkError<UnmuteMemberError>> {
        let community_id = required(self.community_id, "community_id")?;
        let user_id = required(self.user_id, "user_id")?;
        self.client
            .call::<Ignored, _>(ApiRequest::delete(format!(
                "/v1/communities/{community_id}/members/{user_id}/mute"
            )))
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::get_invite_code_status`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetInviteCodeStatus {
    client: Client,
    code: Option<String>,
}

service_error! {
    /// Errors for [`Client::get_invite_code_status`].
    GetInviteCodeStatusError {}
}

impl GetInviteCodeStatus {
    /// The invite code. Required. Only letters, digits, `-`, and `_`, at most 64 characters.
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<InviteCodeStatus, SdkError<GetInviteCodeStatusError>> {
        let code = required(self.code, "code")?;
        let valid = (1..=64).contains(&code.len())
            && code
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !valid {
            return Err(invalid("code", "only letters, digits, `-` and `_`, at most 64").into());
        }
        let data = self
            .client
            .call(ApiRequest::get(format!("/v1/invite-codes/{code}")))
            .await?;
        require_data(data)
    }
}
