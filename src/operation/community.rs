//! 社区与成员：社区信息、成员数、社区主、成员列表、身份组、禁言、解封、邀请码。

use std::time::Duration;

use super::{ids_json, invalid, required};
use crate::client::{require_data, ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{ChannelId, CommunityId, RoleId, UserId};
use crate::model::{Community, InviteCodeStatus, Role, User};
use crate::Client;

impl Client {
    /// 查询社区基本信息。`GET /bot/v1/communities/{community_id}`
    ///
    /// 社区不存在时服务端返回笼统的失败（业务码 0），落在 `Unhandled` 里。
    pub fn get_community(&self) -> GetCommunity {
        GetCommunity {
            client: self.clone(),
            community_id: None,
        }
    }

    /// 查询社区成员数量。`GET /bot/v1/communities/{community_id}/members/count`
    ///
    /// 社区不存在时返回 0，而不是错误。
    pub fn get_member_count(&self) -> GetMemberCount {
        GetMemberCount {
            client: self.clone(),
            community_id: None,
        }
    }

    /// 查询社区主。`GET /bot/v1/communities/{community_id}/owner`
    ///
    /// 社区不存在时服务端返回业务码 1004（被当成了数据库错误），落在 `Unhandled` 里。
    pub fn get_community_owner(&self) -> GetCommunityOwner {
        GetCommunityOwner {
            client: self.clone(),
            community_id: None,
        }
    }

    /// 社区成员列表，单页查询。`GET /bot/v1/communities/{community_id}/members`
    ///
    /// 按页码翻页，页码从 1 开始；**返回数量少于每页条数时表示已到最后一页**。
    /// 列表排序不稳定，翻页过程中如果有成员进出，结果可能重复或遗漏。
    pub fn list_members(&self) -> ListMembers {
        ListMembers {
            client: self.clone(),
            community_id: None,
            page: None,
            limit: None,
            keyword: None,
        }
    }

    /// 社区的身份组列表。`GET /bot/v1/communities/{community_id}/roles`
    ///
    /// 社区不存在时只返回默认身份组。
    pub fn list_roles(&self) -> ListRoles {
        ListRoles {
            client: self.clone(),
            community_id: None,
        }
    }

    /// 身份组下的成员列表，单页查询。
    /// `GET /bot/v1/communities/{community_id}/roles/{role_id}/members`
    ///
    /// 按游标翻页：把上一页最后一个成员的 ID 传给 [`after`](ListRoleMembers::after)。
    /// **只能以「返回空页」判断结束**：服务端会过滤掉部分用户，不满一页不代表已到最后。
    /// 每页最多 50 条；带关键词搜索时分页参数无效，固定返回前 20 条。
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

    /// 修改成员的身份组：一次可以同时添加和移除。`PATCH /bot/v1/communities/{community_id}/roles`
    ///
    /// Bot 需要「管理身份组」权限。
    pub fn update_member_roles(&self) -> UpdateMemberRoles {
        UpdateMemberRoles {
            client: self.clone(),
            community_id: None,
            member_id: None,
            add: Vec::new(),
            remove: Vec::new(),
        }
    }

    /// 解封成员。`DELETE /bot/v1/communities/{community_id}/ban`
    pub fn unban_member(&self) -> UnbanMember {
        UnbanMember {
            client: self.clone(),
            community_id: None,
            user_id: None,
        }
    }

    /// 禁言成员。`POST /bot/v1/communities/{community_id}/members/{user_id}/mute`
    pub fn mute_member(&self) -> MuteMember {
        MuteMember {
            client: self.clone(),
            community_id: None,
            user_id: None,
            duration: None,
            channel_id: None,
        }
    }

    /// 解除禁言。`DELETE /bot/v1/communities/{community_id}/members/{user_id}/mute`
    pub fn unmute_member(&self) -> UnmuteMember {
        UnmuteMember {
            client: self.clone(),
            community_id: None,
            user_id: None,
        }
    }

    /// 查询邀请码状态。`GET /bot/v1/invite-codes/{code}`
    pub fn get_invite_code_status(&self) -> GetInviteCodeStatus {
        GetInviteCodeStatus {
            client: self.clone(),
            code: None,
        }
    }
}

macro_rules! community_id_setter {
    () => {
        /// 社区，必填。
        pub fn community_id(mut self, community_id: impl Into<CommunityId>) -> Self {
            self.community_id = Some(community_id.into());
            self
        }
    };
}

// ---------------------------------------------------------------------------

/// [`Client::get_community`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetCommunity {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// [`Client::get_community`] 的错误。
    GetCommunityError {}
}

impl GetCommunity {
    community_id_setter!();

    /// 发送请求。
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

/// [`Client::get_member_count`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetMemberCount {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// [`Client::get_member_count`] 的错误。
    GetMemberCountError {}
}

impl GetMemberCount {
    community_id_setter!();

    /// 发送请求。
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

/// [`Client::get_community_owner`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetCommunityOwner {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// [`Client::get_community_owner`] 的错误。
    GetCommunityOwnerError {}
}

impl GetCommunityOwner {
    community_id_setter!();

    /// 发送请求，返回社区主的用户 ID。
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

/// [`Client::list_members`] 的请求构造器。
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
    /// [`Client::list_members`] 的错误。
    ListMembersError {
        /// 搜索服务异常，或页码越界。
        SearchUnavailable = 1010 => "member search failed or the page is out of range",
    }
}

impl ListMembers {
    community_id_setter!();

    /// 页码，从 1 开始，缺省为 1。
    pub fn page(mut self, page: u32) -> Self {
        self.page = Some(page);
        self
    }

    /// 每页条数，缺省为 20。
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// 按关键词搜索成员。
    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keyword = Some(keyword.into());
        self
    }

    /// 发送请求。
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

/// [`Client::list_roles`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct ListRoles {
    client: Client,
    community_id: Option<CommunityId>,
}

service_error! {
    /// [`Client::list_roles`] 的错误。
    ListRolesError {}
}

impl ListRoles {
    community_id_setter!();

    /// 发送请求。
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

/// [`Client::list_role_members`] 的请求构造器。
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
    /// [`Client::list_role_members`] 的错误。
    ListRoleMembersError {}
}

/// 身份组成员列表每页的最大条数。
pub const MAX_ROLE_MEMBERS_PAGE: u32 = 50;

impl ListRoleMembers {
    community_id_setter!();

    /// 身份组，必填。
    pub fn role_id(mut self, role_id: impl Into<RoleId>) -> Self {
        self.role_id = Some(role_id.into());
        self
    }

    /// 游标：上一页最后一个成员的 ID。不设置表示第一页。
    pub fn after(mut self, user_id: impl Into<UserId>) -> Self {
        self.after = Some(user_id.into());
        self
    }

    /// 每页条数，缺省为 20，最多 [`MAX_ROLE_MEMBERS_PAGE`]。
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// 按关键词搜索。带关键词时分页参数无效，固定返回前 20 条。
    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keyword = Some(keyword.into());
        self
    }

    /// 发送请求。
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

/// [`Client::update_member_roles`] 的请求构造器。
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
    /// [`Client::update_member_roles`] 的错误。
    UpdateMemberRolesError {
        /// Bot 没有「管理身份组」权限，或不在该社区。
        PermissionDenied = 1200 => "the bot lacks the manage-roles permission or is not in the community",
    }
}

impl UpdateMemberRoles {
    community_id_setter!();

    /// 成员，必填。
    pub fn member_id(mut self, member_id: impl Into<UserId>) -> Self {
        self.member_id = Some(member_id.into());
        self
    }

    /// 追加一个要添加的身份组。
    pub fn add_role(mut self, role_id: impl Into<RoleId>) -> Self {
        self.add.push(role_id.into());
        self
    }

    /// 追加一个要移除的身份组。
    pub fn remove_role(mut self, role_id: impl Into<RoleId>) -> Self {
        self.remove.push(role_id.into());
        self
    }

    /// 发送请求。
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

/// [`Client::unban_member`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UnbanMember {
    client: Client,
    community_id: Option<CommunityId>,
    user_id: Option<UserId>,
}

service_error! {
    /// [`Client::unban_member`] 的错误。
    UnbanMemberError {}
}

impl UnbanMember {
    community_id_setter!();

    /// 要解封的用户，必填。
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// 发送请求。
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

/// [`Client::mute_member`] 的请求构造器。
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
    /// [`Client::mute_member`] 的错误。
    MuteMemberError {
        /// Bot 没有禁言权限，或不在该社区。
        PermissionDenied = 1200 => "the bot lacks the mute-members permission or is not in the community",
    }
}

impl MuteMember {
    community_id_setter!();

    /// 要禁言的成员，必填。
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// 禁言时长，必填，精度为秒。
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// 只在某个频道禁言。不设置表示整个社区。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<(), SdkError<MuteMemberError>> {
        let community_id = required(self.community_id, "community_id")?;
        let user_id = required(self.user_id, "user_id")?;
        let duration = required(self.duration, "duration")?;
        // 服务端用 i32 存「当前时间 + 时长」，时长过大会溢出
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

/// 禁言时长上限：10 年。
const MAX_MUTE_SECS: i32 = 10 * 365 * 24 * 3600;

// ---------------------------------------------------------------------------

/// [`Client::unmute_member`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UnmuteMember {
    client: Client,
    community_id: Option<CommunityId>,
    user_id: Option<UserId>,
}

service_error! {
    /// [`Client::unmute_member`] 的错误。
    UnmuteMemberError {
        /// Bot 没有禁言权限，或不在该社区。
        PermissionDenied = 1200 => "the bot lacks the mute-members permission or is not in the community",
    }
}

impl UnmuteMember {
    community_id_setter!();

    /// 要解除禁言的成员，必填。
    pub fn user_id(mut self, user_id: impl Into<UserId>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// 发送请求。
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

/// [`Client::get_invite_code_status`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetInviteCodeStatus {
    client: Client,
    code: Option<String>,
}

service_error! {
    /// [`Client::get_invite_code_status`] 的错误。
    GetInviteCodeStatusError {}
}

impl GetInviteCodeStatus {
    /// 邀请码，必填。只允许字母、数字、`-`、`_`，最长 64 个字符。
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// 发送请求。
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
