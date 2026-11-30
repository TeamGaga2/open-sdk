//! Success and failure cases for each API, checked against the tgg-open route table's path, method, and body.

mod common;

use std::time::Duration;

use common::{fail, ok, setup};
use serde_json::json;
use teamgaga_bot::model::{
    Attachment, ChannelType, Command, CommandOption, CommandOptionType, CommandType,
    InviteCodeState, MessageType, UserCard, VisibleLevel,
};
use teamgaga_bot::operation::channel::{CreateLinkChannelError, UpdateLinkChannelError};
use teamgaga_bot::operation::command::{
    DeleteCommandError, InstallCommandsError, UpdateCommandError,
};
use teamgaga_bot::operation::community::{
    ListMembersError, MuteMemberError, UnmuteMemberError, UpdateMemberRolesError,
};
use teamgaga_bot::operation::message::{
    GetMessageError, SendMarkdownMessageError, SendMessageError, SetMessageSlotsError,
};
use teamgaga_bot::operation::user::{DeleteUserCardError, SetUserCardError};
use teamgaga_bot::{
    BotId, BuildError, ChannelId, CommandId, CommunityId, MessageId, RoleId, SdkError, UserId,
};
use wiremock::matchers::{body_json, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, ResponseTemplate};

const C: CommunityId = CommunityId::new(9);
const CH: ChannelId = ChannelId::new(1);
const M: MessageId = MessageId::new(2);
const U: UserId = UserId::new(7);
const BOT: BotId = BotId::new(20);

fn is_unhandled<E: std::fmt::Debug>(err: &SdkError<E>, code: i32) -> bool {
    format!("{err:?}").contains(&format!("Unhandled {{ code: {code}"))
}

// ---------------------------------------------------------------------------
// Bot and users
// ---------------------------------------------------------------------------

#[tokio::test]
async fn get_me() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/me"))
        .respond_with(ok(json!({
            "bot_id": "20", "name": "bot", "username": "b1", "token": "secret",
            "permissions": "8", "type": 1, "avatar": null, "privacy_mode": 1, "created_at": 10
        })))
        .mount(&server)
        .await;
    let me = client.get_me().send().await.unwrap();
    assert_eq!(me.bot_id, BOT);
    assert_eq!(me.permissions, 8);
    assert_eq!(me.bot_type, 1);
}

#[tokio::test]
async fn get_me_unhandled() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/me"))
        .respond_with(fail(1004))
        .mount(&server)
        .await;
    let err = client.get_me().send().await.unwrap_err();
    assert!(is_unhandled(&err, 1004), "{err:?}");
}

#[tokio::test]
async fn get_user() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/users/7"))
        .and(query_param("community_id", "9"))
        .respond_with(ok(json!({
            "user_id": "7", "username": "u", "nickname": "n", "joined_at": 1,
            "community_joined_at": 2, "role_ids": ["3"], "community_nickname": "cn", "bot": 0
        })))
        .mount(&server)
        .await;
    let user = client
        .get_user()
        .user_id(U)
        .community_id(C)
        .send()
        .await
        .unwrap();
    assert_eq!(user.registered_at, Some(1));
    assert_eq!(user.community_joined_at, Some(2));
    assert_eq!(user.is_bot, Some(false));
}

#[tokio::test]
async fn get_user_not_found_is_unhandled_1009() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/users/7"))
        .and(query_param_is_missing("community_id"))
        .respond_with(fail(1009))
        .mount(&server)
        .await;
    let err = client.get_user().user_id(U).send().await.unwrap_err();
    assert!(is_unhandled(&err, 1009), "{err:?}");
}

#[tokio::test]
async fn set_user_card() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/users/7/cards"))
        .and(body_json(json!({
            "community_id": "9",
            "data": {"primary": {"upper": "Lv.10", "lower": "gold"}, "secondary": [{"upper": "wins", "lower": "42"}]},
            "provider_user_id": "steam-1"
        })))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .set_user_card()
        .user_id(U)
        .community_id(C)
        .card(UserCard::new("Lv.10").lower("gold").secondary("wins", "42"))
        .provider_user_id("steam-1")
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn set_user_card_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/users/7/cards"))
        .respond_with(fail(1200))
        .mount(&server)
        .await;
    let err = client
        .set_user_card()
        .user_id(U)
        .community_id(C)
        .card(UserCard::new("x"))
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(SetUserCardError::PermissionDenied)
    );
    let err = client
        .set_user_card()
        .user_id(U)
        .community_id(C)
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("card"))
    ));
}

#[tokio::test]
async fn delete_user_card() {
    let (server, client) = setup().await;
    Mock::given(method("DELETE"))
        .and(path("/api/bot/v1/users/7/cards"))
        .and(query_param("community_id", "9"))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .delete_user_card()
        .user_id(U)
        .community_id(C)
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn delete_user_card_error() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/users/7/cards"))
        .respond_with(fail(1003))
        .mount(&server)
        .await;
    let err = client
        .delete_user_card()
        .user_id(U)
        .community_id(C)
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(DeleteUserCardError::InvalidRequest)
    );
}

// ---------------------------------------------------------------------------
// Channels
// ---------------------------------------------------------------------------

#[tokio::test]
async fn list_channels() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/communities/9/channels"))
        .respond_with(ok(json!([{
            "channel_id": "1", "community_id": "9", "parent_id": "0", "name": "events",
            "position": 1, "type": 13, "description": "", "link": "https://x.com"
        }])))
        .mount(&server)
        .await;
    let channels = client.list_channels().community_id(C).send().await.unwrap();
    assert_eq!(channels[0].channel_type, ChannelType::LINK);
    assert_eq!(channels[0].link.as_deref(), Some("https://x.com"));
}

#[tokio::test]
async fn list_channels_failure_and_missing_field() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/channels"))
        .respond_with(fail(1004))
        .mount(&server)
        .await;
    assert!(is_unhandled(
        &client
            .list_channels()
            .community_id(C)
            .send()
            .await
            .unwrap_err(),
        1004
    ));
    let err = client.list_channels().send().await.unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("community_id"))
    ));
}

#[tokio::test]
async fn create_link_channel() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/communities/9/channels"))
        .and(body_json(
            json!({"name": "events hub", "link": "teamgaga://mini/a", "parent_id": "5"}),
        ))
        .respond_with(ok(json!({"channel_id": "11"})))
        .mount(&server)
        .await;
    let created = client
        .create_link_channel()
        .community_id(C)
        .name(" events hub ")
        .link("teamgaga://mini/a")
        .parent_id(ChannelId::new(5))
        .send()
        .await
        .unwrap();
    assert_eq!(created.channel_id, ChannelId::new(11));
}

#[tokio::test]
async fn create_link_channel_validates_locally() {
    let (_server, client) = setup().await;
    let err = client
        .create_link_channel()
        .community_id(C)
        .name("n")
        .link("javascript:alert(1)")
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::InvalidField { field: "link", .. })
    ));
    let err = client
        .create_link_channel()
        .community_id(C)
        .name("   ")
        .link("https://x.com")
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::InvalidField { field: "name", .. })
    ));
}

#[tokio::test]
async fn update_link_channel() {
    let (server, client) = setup().await;
    Mock::given(method("PATCH"))
        .and(path("/api/bot/v1/communities/9/channels/1"))
        .and(body_json(json!({"link": "https://x.com/new"})))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .update_link_channel()
        .community_id(C)
        .channel_id(CH)
        .link("https://x.com/new")
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn update_link_channel_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/channels/1"))
        .respond_with(fail(1002))
        .mount(&server)
        .await;
    let err = client
        .update_link_channel()
        .community_id(C)
        .channel_id(CH)
        .link("https://x.com")
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(UpdateLinkChannelError::ChannelNotFound)
    );
}

// ---------------------------------------------------------------------------
// Community and members
// ---------------------------------------------------------------------------

#[tokio::test]
async fn get_community() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/communities/9"))
        .respond_with(ok(json!({
            "community_id": "9", "owner_id": "7", "name": "community", "icon": "i",
            "description": "d", "private": false
        })))
        .mount(&server)
        .await;
    let community = client.get_community().community_id(C).send().await.unwrap();
    assert_eq!(community.owner_id, U);
}

#[tokio::test]
async fn get_community_not_found_is_unhandled_0() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9"))
        .respond_with(fail(0))
        .mount(&server)
        .await;
    assert!(is_unhandled(
        &client
            .get_community()
            .community_id(C)
            .send()
            .await
            .unwrap_err(),
        0
    ));
}

#[tokio::test]
async fn get_member_count() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/communities/9/members/count"))
        .respond_with(ok(json!(42)))
        .mount(&server)
        .await;
    assert_eq!(
        client
            .get_member_count()
            .community_id(C)
            .send()
            .await
            .unwrap(),
        42
    );
}

#[tokio::test]
async fn get_member_count_rate_limited() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/members/count"))
        .respond_with(ResponseTemplate::new(429).set_body_string("Too Many Requests"))
        .mount(&server)
        .await;
    let err = client
        .get_member_count()
        .community_id(C)
        .send()
        .await
        .unwrap_err();
    assert!(matches!(err, SdkError::RateLimited));
    assert!(err.is_retryable());
}

#[tokio::test]
async fn get_community_owner() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/communities/9/owner"))
        .respond_with(ok(json!("7")))
        .mount(&server)
        .await;
    assert_eq!(
        client
            .get_community_owner()
            .community_id(C)
            .send()
            .await
            .unwrap(),
        U
    );
}

#[tokio::test]
async fn get_community_owner_not_found() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/owner"))
        .respond_with(fail(1004))
        .mount(&server)
        .await;
    assert!(is_unhandled(
        &client
            .get_community_owner()
            .community_id(C)
            .send()
            .await
            .unwrap_err(),
        1004
    ));
}

#[tokio::test]
async fn list_members() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/communities/9/members"))
        .and(query_param("after", "2"))
        .and(query_param("limit", "50"))
        .and(query_param("keyword", "xiao ming&"))
        .respond_with(ok(
            json!([{"user_id": "7", "username": "u", "nickname": "n"}]),
        ))
        .mount(&server)
        .await;
    let members = client
        .list_members()
        .community_id(C)
        .page(2)
        .limit(50)
        .keyword("xiao ming&")
        .send()
        .await
        .unwrap();
    assert_eq!(members[0].user_id, U);
}

#[tokio::test]
async fn list_members_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/members"))
        .respond_with(fail(1010))
        .mount(&server)
        .await;
    let err = client
        .list_members()
        .community_id(C)
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(ListMembersError::SearchUnavailable)
    );
    let err = client
        .list_members()
        .community_id(C)
        .page(0)
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::InvalidField { field: "page", .. })
    ));
}

#[tokio::test]
async fn list_roles() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/communities/9/roles"))
        .respond_with(ok(json!([{
            "community_id": "9", "role_id": "3", "color": 255, "visible": true, "type": 0,
            "mentionable": false, "name": "admin", "permissions": "-9223372036854775808", "position": 1, "tags": null
        }])))
        .mount(&server)
        .await;
    let roles = client.list_roles().community_id(C).send().await.unwrap();
    assert_eq!(roles[0].role_id, RoleId::new(3));
    assert_eq!(roles[0].permissions, 1 << 63);
}

#[tokio::test]
async fn list_roles_unauthorized() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/roles"))
        .respond_with(
            ResponseTemplate::new(401)
                .set_body_json(json!({"status": false, "code": 1103, "message": "", "data": null})),
        )
        .mount(&server)
        .await;
    let err = client
        .list_roles()
        .community_id(C)
        .send()
        .await
        .unwrap_err();
    assert!(matches!(err, SdkError::Unauthorized));
    assert!(!err.is_retryable());
}

#[tokio::test]
async fn list_role_members() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/communities/9/roles/3/members"))
        .and(query_param("after", "100"))
        .and(query_param("limit", "50"))
        .respond_with(ok(json!([])))
        .mount(&server)
        .await;
    let page = client
        .list_role_members()
        .community_id(C)
        .role_id(RoleId::new(3))
        .after(UserId::new(100))
        .limit(50)
        .send()
        .await
        .unwrap();
    assert!(page.is_empty());
}

#[tokio::test]
async fn list_role_members_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/roles/3/members"))
        .respond_with(
            ResponseTemplate::new(403)
                .set_body_json(json!({"status": false, "code": 1002, "message": "", "data": null})),
        )
        .mount(&server)
        .await;
    let err = client
        .list_role_members()
        .community_id(C)
        .role_id(RoleId::new(3))
        .send()
        .await
        .unwrap_err();
    assert!(
        matches!(err, SdkError::AppDisabled),
        "403 + 1002 means the app is disabled: {err:?}"
    );
    let err = client
        .list_role_members()
        .community_id(C)
        .role_id(RoleId::new(3))
        .limit(51)
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::InvalidField { field: "limit", .. })
    ));
}

#[tokio::test]
async fn update_member_roles() {
    let (server, client) = setup().await;
    Mock::given(method("PATCH"))
        .and(path("/api/bot/v1/communities/9/roles"))
        .and(body_json(
            json!({"member_id": "7", "add_role_ids": ["3", "4"], "del_role_ids": ["5"]}),
        ))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .update_member_roles()
        .community_id(C)
        .member_id(U)
        .add_role(RoleId::new(3))
        .add_role(RoleId::new(4))
        .remove_role(RoleId::new(5))
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn update_member_roles_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/roles"))
        .respond_with(fail(1200))
        .mount(&server)
        .await;
    let err = client
        .update_member_roles()
        .community_id(C)
        .member_id(U)
        .add_role(RoleId::new(3))
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(UpdateMemberRolesError::PermissionDenied)
    );
    let err = client
        .update_member_roles()
        .community_id(C)
        .member_id(U)
        .send()
        .await
        .unwrap_err();
    assert!(matches!(err, SdkError::Build(_)));
}

#[tokio::test]
async fn unban_member() {
    let (server, client) = setup().await;
    Mock::given(method("DELETE"))
        .and(path("/api/bot/v1/communities/9/ban"))
        .and(query_param("user_id", "7"))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .unban_member()
        .community_id(C)
        .user_id(U)
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn unban_member_db_failure() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/ban"))
        .respond_with(fail(2003))
        .mount(&server)
        .await;
    assert!(is_unhandled(
        &client
            .unban_member()
            .community_id(C)
            .user_id(U)
            .send()
            .await
            .unwrap_err(),
        2003
    ));
}

#[tokio::test]
async fn mute_member() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/communities/9/members/7/mute"))
        .and(body_json(json!({"mute_time": 600, "channel_id": "1"})))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .mute_member()
        .community_id(C)
        .user_id(U)
        .duration(Duration::from_secs(600))
        .channel_id(CH)
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn mute_member_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/members/7/mute"))
        .respond_with(ResponseTemplate::new(502).set_body_string("<html>bad gateway</html>"))
        .mount(&server)
        .await;
    let err = client
        .mute_member()
        .community_id(C)
        .user_id(U)
        .duration(Duration::from_secs(60))
        .send()
        .await
        .unwrap_err();
    assert!(matches!(err, SdkError::Http { status: 502, .. }), "{err:?}");
    assert!(err.is_retryable());
    let err = client
        .mute_member()
        .community_id(C)
        .user_id(U)
        .duration(Duration::from_millis(10))
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::InvalidField {
            field: "duration",
            ..
        })
    ));
}

#[tokio::test]
async fn unmute_member() {
    let (server, client) = setup().await;
    Mock::given(method("DELETE"))
        .and(path("/api/bot/v1/communities/9/members/7/mute"))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .unmute_member()
        .community_id(C)
        .user_id(U)
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn unmute_member_failure() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/members/7/mute"))
        .respond_with(fail(1200))
        .mount(&server)
        .await;
    assert!(matches!(
        client
            .unmute_member()
            .community_id(C)
            .user_id(U)
            .send()
            .await,
        Err(SdkError::Service(UnmuteMemberError::PermissionDenied))
    ));
}

#[tokio::test]
async fn mute_member_permission_denied() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/members/7/mute"))
        .respond_with(fail(1200))
        .mount(&server)
        .await;
    assert!(matches!(
        client
            .mute_member()
            .community_id(C)
            .user_id(U)
            .duration(Duration::from_secs(60))
            .send()
            .await,
        Err(SdkError::Service(MuteMemberError::PermissionDenied))
    ));
}

#[tokio::test]
async fn create_link_channel_permission_denied() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/channels"))
        .respond_with(fail(1200))
        .mount(&server)
        .await;
    assert!(matches!(
        client
            .create_link_channel()
            .community_id(C)
            .name("events hub")
            .link("teamgaga://mini/a")
            .send()
            .await,
        Err(SdkError::Service(CreateLinkChannelError::PermissionDenied))
    ));
}

#[tokio::test]
async fn get_invite_code_status() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/invite-codes/aB3_-x"))
        .respond_with(ok(
            json!({"status": "expired", "community_id": "9", "inviter_id": "7"}),
        ))
        .mount(&server)
        .await;
    let status = client
        .get_invite_code_status()
        .code("aB3_-x")
        .send()
        .await
        .unwrap();
    assert_eq!(status.status, InviteCodeState::Expired);
    assert_eq!(status.inviter_id, Some(U));
    assert_eq!(status.expires_at, None);
}

#[tokio::test]
async fn get_invite_code_status_rejects_bad_code() {
    let (_server, client) = setup().await;
    let err = client
        .get_invite_code_status()
        .code("a/../b")
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::InvalidField { field: "code", .. })
    ));
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

#[tokio::test]
async fn send_message() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/messages"))
        .and(body_json(json!({
            "channel_id": "1",
            "content": "hi",
            "attachments": [{"filename": "a.png", "url": "https://x/a.png", "size": 3, "width": 1, "height": 2}],
            "ephemeral": true,
            "user_ids": ["7"],
            "disable_reactions": false,
            "reactions": [{"name": "👍"}],
            "type": 7,
            "quote_id": "2",
            "nonce": "99"
        })))
        .respond_with(ok(json!({"message_id": "123"})))
        .mount(&server)
        .await;
    let sent = client
        .send_message()
        .channel_id(CH)
        .content("hi")
        .attachment(Attachment::new("a.png", "https://x/a.png", 3).dimensions(1, 2))
        .ephemeral_to([U])
        .allow_user_reactions(true)
        .reaction("👍")
        .message_type(MessageType::RICH_TEXT)
        .quote(M)
        .nonce(99)
        .send()
        .await
        .unwrap();
    assert_eq!(sent.message_id, MessageId::new(123));
}

#[tokio::test]
async fn send_message_with_zero_id_is_not_delivered() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/messages"))
        .respond_with(ok(json!({"message_id": "0"})))
        .mount(&server)
        .await;
    let err = client
        .send_message()
        .channel_id(CH)
        .content("hi")
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(SendMessageError::NotDelivered)
    );
}

#[tokio::test]
async fn send_message_validates_locally_and_sends_nothing() {
    let (server, client) = setup().await;
    let err = client
        .send_message()
        .channel_id(CH)
        .content("x".repeat(5_001))
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::InvalidField {
            field: "content",
            ..
        })
    ));
    let err = client
        .send_message()
        .content("hi")
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("channel_id"))
    ));
    let err = client
        .send_message()
        .channel_id(CH)
        .content("hi")
        .ephemeral_to(Vec::<UserId>::new())
        .send()
        .await
        .unwrap_err();
    assert!(matches!(err, SdkError::Build(_)));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn send_markdown_message() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/md_messages"))
        .and(body_json(
            json!({"channel_id": "1", "content": "**hi**", "title": "T"}),
        ))
        .respond_with(ok(json!({"message_id": "5"})))
        .mount(&server)
        .await;
    let sent = client
        .send_markdown_message()
        .channel_id(CH)
        .content("**hi**")
        .title("T")
        .send()
        .await
        .unwrap();
    assert_eq!(sent.message_id, MessageId::new(5));
}

#[tokio::test]
async fn send_markdown_message_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/md_messages"))
        .respond_with(ok(json!({"message_id": "0"})))
        .mount(&server)
        .await;
    let err = client
        .send_markdown_message()
        .channel_id(CH)
        .content("x")
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(SendMarkdownMessageError::NotDelivered)
    );
    let err = client
        .send_markdown_message()
        .channel_id(CH)
        .content("x".repeat(6_001))
        .send()
        .await
        .unwrap_err();
    assert!(matches!(err, SdkError::Build(_)));
}

#[tokio::test]
async fn batch_send_message() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/messages/batch"))
        .and(body_json(
            json!({"items": [{"channel_ids": ["1", "3"], "content": "hi"}]}),
        ))
        .respond_with(ok(json!(["3"])))
        .mount(&server)
        .await;
    let output = client
        .batch_send_message()
        .channel_ids([1u64, 3])
        .content("hi")
        .send()
        .await
        .unwrap();
    assert_eq!(output.failed_channel_ids, vec![ChannelId::new(3)]);
}

#[tokio::test]
async fn batch_send_message_requires_channels() {
    let (_server, client) = setup().await;
    let err = client
        .batch_send_message()
        .content("hi")
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("channel_ids"))
    ));
}

#[tokio::test]
async fn get_message() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/channels/1/messages/2"))
        .respond_with(ok(json!({
            "message_id": "2", "channel_id": "1", "community_id": "9", "author_id": "7",
            "type": 0, "content": "hi", "is_updated": true
        })))
        .mount(&server)
        .await;
    let message = client
        .get_message()
        .channel_id(CH)
        .message_id(M)
        .send()
        .await
        .unwrap();
    assert_eq!(message.author_id, U);
    assert!(message.is_updated);
}

#[tokio::test]
async fn get_message_errors() {
    let (server, client) = setup().await;
    for (code, expected) in [
        (1002, GetMessageError::NotFound),
        (1200, GetMessageError::PermissionDenied),
        (1212, GetMessageError::BotBanned),
        (2402, GetMessageError::UnknownChannelType),
        (1119, GetMessageError::UserLogoff),
    ] {
        server.reset().await;
        Mock::given(path("/api/bot/v1/channels/1/messages/2"))
            .respond_with(fail(code))
            .mount(&server)
            .await;
        let err = client
            .get_message()
            .channel_id(CH)
            .message_id(M)
            .send()
            .await
            .unwrap_err();
        let service = err.into_service_error().unwrap();
        assert_eq!(service.code(), Some(code));
        assert_eq!(service, expected);
    }
}

#[tokio::test]
async fn edit_message() {
    let (server, client) = setup().await;
    Mock::given(method("PATCH"))
        .and(path("/api/bot/v1/messages/2"))
        .and(body_json(json!({"channel_id": "1", "content": "edited"})))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .edit_message()
        .channel_id(CH)
        .message_id(M)
        .content("edited")
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn edit_message_failure() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/messages/2"))
        .respond_with(fail(1009))
        .mount(&server)
        .await;
    let err = client
        .edit_message()
        .channel_id(CH)
        .message_id(M)
        .content("x")
        .send()
        .await
        .unwrap_err();
    assert!(is_unhandled(&err, 1009));
}

#[tokio::test]
async fn retract_message() {
    let (server, client) = setup().await;
    Mock::given(method("DELETE"))
        .and(path("/api/bot/v1/channels/1/messages/2"))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .retract_message()
        .channel_id(CH)
        .message_id(M)
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn retract_message_decode_error() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/channels/1/messages/2"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
        .mount(&server)
        .await;
    let err = client
        .retract_message()
        .channel_id(CH)
        .message_id(M)
        .send()
        .await
        .unwrap_err();
    assert!(
        matches!(err, SdkError::Decode { ref body, .. } if body == "not json"),
        "{err:?}"
    );
}

#[tokio::test]
async fn set_reaction() {
    let (server, client) = setup().await;
    Mock::given(method("PATCH"))
        .and(path("/api/bot/v1/channels/1/messages/2/reaction"))
        .and(body_json(json!({"name": "👍", "enable": false})))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .set_reaction()
        .channel_id(CH)
        .message_id(M)
        .name("👍")
        .enabled(false)
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn set_reaction_failure() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/channels/1/messages/2/reaction"))
        .respond_with(fail(3002))
        .mount(&server)
        .await;
    let err = client
        .set_reaction()
        .channel_id(CH)
        .message_id(M)
        .name("x")
        .send()
        .await
        .unwrap_err();
    assert!(is_unhandled(&err, 3002));
}

#[tokio::test]
async fn set_message_slots() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/messages/keys"))
        .and(body_json(json!({"keys": ["count_1", "user_2"], "member_id": "7", "message_id": "2", "channel_id": "1"})))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .set_message_slots()
        .channel_id(CH)
        .message_id(M)
        .member_id(U)
        .slot("count_1")
        .slot("user_2")
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn set_message_slots_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/messages/keys"))
        .respond_with(fail(2403))
        .mount(&server)
        .await;
    let base = client
        .set_message_slots()
        .channel_id(CH)
        .message_id(M)
        .member_id(U);
    let err = base.clone().slot("count_1").send().await.unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(SetMessageSlotsError::MessageNotFound)
    );
    let err = base
        .clone()
        .slot("count_1")
        .slot("count_2")
        .slot("count_3")
        .slot("count_4")
        .send()
        .await
        .unwrap_err();
    assert!(matches!(err, SdkError::Build(_)));
    let err = base.slot("x'--_1").send().await.unwrap_err();
    assert!(matches!(err, SdkError::Build(_)));
}

// ---------------------------------------------------------------------------
// Slash commands
// ---------------------------------------------------------------------------

#[tokio::test]
async fn install_commands() {
    let (server, client) = setup().await;
    Mock::given(method("PUT"))
        .and(path("/api/bot/v1/apps/20/commands"))
        .and(body_json(json!([
            {"name": "roll", "description": "Roll a die", "visible_level": 3, "type": 3,
             "options": [{"name": "sides", "description": null, "type": 4, "required": true,
                          "choices": [{"name": "Six-sided", "value": 6}]}]},
            {"name": "web", "description": null, "visible_level": 0, "type": 1, "command_id": "8",
             "content": {"url": "https://x.com"}}
        ])))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .install_commands()
        .bot_id(BOT)
        .command(
            Command::new("roll", CommandType::ApplicationCommand)
                .description("Roll a die")
                .visible_level(VisibleLevel::Community)
                .option(
                    CommandOption::new("sides", CommandOptionType::Integer)
                        .required(true)
                        .choice("Six-sided", 6i64),
                ),
        )
        .command(
            Command::new("web", CommandType::H5)
                .command_id(CommandId::new(8))
                .content(json!({"url": "https://x.com"})),
        )
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn install_commands_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/apps/20/commands"))
        .respond_with(fail(1200))
        .mount(&server)
        .await;
    let err = client
        .install_commands()
        .bot_id(BOT)
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(InstallCommandsError::PermissionDenied)
    );

    let too_many = (0..26).map(|i| Command::new(format!("c{i}"), CommandType::H5));
    let err = client
        .install_commands()
        .bot_id(BOT)
        .commands(too_many)
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::InvalidField {
            field: "commands",
            ..
        })
    ));
}

#[tokio::test]
async fn update_command() {
    let (server, client) = setup().await;
    Mock::given(method("PATCH"))
        .and(path("/api/bot/v1/apps/20/commands"))
        .and(body_json(json!({"name": "roll", "description": null, "visible_level": 0, "type": 3, "command_id": "8"})))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .update_command()
        .bot_id(BOT)
        .command_id(CommandId::new(8))
        .command(Command::new("roll", CommandType::ApplicationCommand))
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn update_command_not_found() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/apps/20/commands"))
        .respond_with(fail(1002))
        .mount(&server)
        .await;
    let err = client
        .update_command()
        .bot_id(BOT)
        .command_id(CommandId::new(8))
        .command(Command::new("roll", CommandType::ApplicationCommand))
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(UpdateCommandError::CommandNotFound)
    );
}

#[tokio::test]
async fn delete_command() {
    let (server, client) = setup().await;
    Mock::given(method("DELETE"))
        .and(path("/api/bot/v1/apps/20/commands/8"))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    client
        .delete_command()
        .bot_id(BOT)
        .command_id(CommandId::new(8))
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn delete_command_not_found() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/apps/20/commands/8"))
        .respond_with(fail(1002))
        .mount(&server)
        .await;
    let err = client
        .delete_command()
        .bot_id(BOT)
        .command_id(CommandId::new(8))
        .send()
        .await
        .unwrap_err();
    assert_eq!(
        err.into_service_error(),
        Some(DeleteCommandError::CommandNotFound)
    );
}
