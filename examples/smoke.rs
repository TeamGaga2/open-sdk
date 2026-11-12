//! 对真实环境跑一遍全部接口的冒烟测试。参数见 `smoke.env.example`，用 `scripts/smoke.sh` 运行。
//!
//! 每一步输出 PASS / FAIL / SKIP，最后汇总；有 FAIL 时退出码为 1。
//! 「打通」类步骤只验证路由、鉴权和解析：成功或返回该接口的业务错误都算通过，
//! 公共错误（鉴权、限流、网络、解析失败等）算失败。

use std::fmt::Debug;
use std::time::Duration;

use teamgaga_bot::model::{Command, CommandType, UserCard};
use teamgaga_bot::push::{Event, PushFilter};
use teamgaga_bot::{
    ChannelId, Client, CommandId, CommunityId, MessageId, RoleId, SdkError, UserId,
};

#[derive(Default)]
struct Report {
    pass: u32,
    fail: u32,
    skip: u32,
}

impl Report {
    /// 必须成功。
    fn ok<T: Debug, E: Debug>(&mut self, step: &str, result: Result<T, SdkError<E>>) -> Option<T> {
        match result {
            Ok(value) => {
                self.pass += 1;
                println!("PASS {step}: {}", short(&value));
                Some(value)
            }
            Err(err) => {
                self.fail += 1;
                println!("FAIL {step}: {err:?}");
                None
            }
        }
    }

    /// 成功或该接口自己的业务错误都算打通。
    fn reachable<T: Debug, E: Debug>(&mut self, step: &str, result: Result<T, SdkError<E>>) {
        match result {
            Ok(value) => {
                self.pass += 1;
                println!("PASS {step}: {}", short(&value));
            }
            Err(SdkError::Service(err)) => {
                self.pass += 1;
                println!("PASS {step}: 业务错误 {err:?}（接口已打通）");
            }
            Err(err) => {
                self.fail += 1;
                println!("FAIL {step}: {err:?}");
            }
        }
    }

    fn skip(&mut self, step: &str, why: &str) {
        self.skip += 1;
        println!("SKIP {step}: {why}");
    }
}

fn short(value: &impl Debug) -> String {
    let text = format!("{value:?}");
    if text.chars().count() > 160 {
        format!("{}…", text.chars().take(160).collect::<String>())
    } else {
        text
    }
}

fn env_id(name: &str) -> Option<u64> {
    let raw = std::env::var(name).ok()?;
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    match raw.parse() {
        Ok(id) => Some(id),
        Err(_) => {
            eprintln!("{name}={raw} 不是数字，按未填写处理");
            None
        }
    }
}

fn env_flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| v.trim() == "1")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::from_env()?;
    let community = env_id("TGG_COMMUNITY_ID").map(CommunityId::new);
    let channel = env_id("TGG_CHANNEL_ID").map(ChannelId::new);
    let user = env_id("TGG_USER_ID").map(UserId::new);
    let role = env_id("TGG_ROLE_ID").map(RoleId::new);
    let card_message = env_id("TGG_CARD_MESSAGE_ID").map(MessageId::new);
    let push_wait = env_id("TGG_SMOKE_PUSH_WAIT").unwrap_or(60);
    let mut r = Report::default();

    // ---- Bot ----
    let Some(me) = r.ok("get_me", client.get_me().send().await) else {
        println!("\nget_me 失败，Token 或服务地址有误，后续步骤不再执行");
        std::process::exit(1);
    };

    // ---- 推送：先连上，后面发的消息和操作产生的事件都能收到 ----
    let push = match client.push().filter(PushFilter::All).connect().await {
        Ok(mut stream) => {
            r.pass += 1;
            println!("PASS push.connect: 已连接，接下来 {push_wait} 秒内收集事件");
            println!("     （可以在测试频道里手动发一条消息，验证能收到）");
            Some(tokio::spawn(async move {
                let mut events = Vec::new();
                let deadline = tokio::time::sleep(Duration::from_secs(push_wait));
                tokio::pin!(deadline);
                loop {
                    tokio::select! {
                        _ = &mut deadline => break,
                        item = stream.next() => match item {
                            Some(Ok(event)) => {
                                println!("     push 收到: {}", short(&event));
                                events.push(event);
                            }
                            Some(Err(err)) => return Err(format!("{err:?}")),
                            None => return Err("推送流意外结束".to_string()),
                        },
                    }
                }
                Ok(events)
            }))
        }
        Err(err) => {
            r.fail += 1;
            println!("FAIL push.connect: {err:?}");
            None
        }
    };

    // ---- 社区 ----
    if let Some(c) = community {
        r.ok(
            "get_community",
            client.get_community().community_id(c).send().await,
        );
        r.ok(
            "get_member_count",
            client.get_member_count().community_id(c).send().await,
        );
        r.ok(
            "get_community_owner",
            client.get_community_owner().community_id(c).send().await,
        );
        r.ok(
            "list_members",
            client
                .list_members()
                .community_id(c)
                .page(1)
                .limit(5)
                .send()
                .await
                .map(|members| members.len()),
        );
        r.ok(
            "list_roles",
            client
                .list_roles()
                .community_id(c)
                .send()
                .await
                .map(|roles| roles.len()),
        );
        r.ok(
            "list_channels",
            client
                .list_channels()
                .community_id(c)
                .send()
                .await
                .map(|channels| channels.len()),
        );
        match role {
            Some(ro) => {
                r.ok(
                    "list_role_members",
                    client
                        .list_role_members()
                        .community_id(c)
                        .role_id(ro)
                        .limit(5)
                        .send()
                        .await
                        .map(|members| members.len()),
                );
            }
            None => r.skip("list_role_members", "未填 TGG_ROLE_ID"),
        }
    } else {
        for step in [
            "get_community",
            "get_member_count",
            "get_community_owner",
            "list_members",
            "list_roles",
            "list_channels",
            "list_role_members",
        ] {
            r.skip(step, "未填 TGG_COMMUNITY_ID");
        }
    }

    let code = std::env::var("TGG_INVITE_CODE")
        .ok()
        .filter(|c| !c.trim().is_empty())
        .unwrap_or_else(|| "sdksmoke0".to_string());
    r.reachable(
        "get_invite_code_status",
        client.get_invite_code_status().code(code).send().await,
    );

    // ---- 消息 ----
    if let Some(ch) = channel {
        let sent = r.ok(
            "send_message",
            client
                .send_message()
                .channel_id(ch)
                .content("SDK 冒烟测试：文本消息（稍后撤回）")
                .allow_user_reactions(true)
                .send()
                .await,
        );
        if let Some(sent) = sent {
            let m = sent.message_id;
            r.ok(
                "get_message",
                client
                    .get_message()
                    .channel_id(ch)
                    .message_id(m)
                    .send()
                    .await,
            );
            r.ok(
                "edit_message",
                client
                    .edit_message()
                    .channel_id(ch)
                    .message_id(m)
                    .content("SDK 冒烟测试：文本消息（已编辑，稍后撤回）")
                    .send()
                    .await,
            );
            // 卡槽按「消息 + 成员」记录，不限消息类型；没给卡片消息时用这条文本消息。
            // 服务端拒绝已有表态的消息，所以要在 set_reaction 之前
            match (card_message.unwrap_or(m), user) {
                (slot_message, Some(u)) => {
                    r.ok(
                        "set_message_slots",
                        client
                            .set_message_slots()
                            .channel_id(ch)
                            .message_id(slot_message)
                            .member_id(u)
                            .slot("x_1")
                            .send()
                            .await,
                    );
                }
                _ => r.skip("set_message_slots", "未填 TGG_USER_ID"),
            }
            r.ok(
                "set_reaction",
                client
                    .set_reaction()
                    .channel_id(ch)
                    .message_id(m)
                    .name("👍")
                    .send()
                    .await,
            );
            r.ok(
                "retract_message",
                client
                    .retract_message()
                    .channel_id(ch)
                    .message_id(m)
                    .send()
                    .await,
            );
        } else {
            for step in [
                "get_message",
                "edit_message",
                "set_reaction",
                "set_message_slots",
                "retract_message",
            ] {
                r.skip(step, "send_message 失败");
            }
        }

        let md = r.ok(
            "send_markdown_message",
            client
                .send_markdown_message()
                .channel_id(ch)
                .title("SDK 冒烟测试")
                .content("**Markdown** 消息（稍后撤回）")
                .send()
                .await,
        );
        if let Some(md) = md {
            r.ok(
                "retract_message(markdown)",
                client
                    .retract_message()
                    .channel_id(ch)
                    .message_id(md.message_id)
                    .send()
                    .await,
            );
        }

        match r.ok(
            "batch_send_message",
            client
                .batch_send_message()
                .channel_id(ch)
                .content("SDK 冒烟测试：批量发送（此接口不返回消息 ID，需手动删除）")
                .send()
                .await,
        ) {
            Some(out) if !out.failed_channel_ids.is_empty() => {
                r.pass -= 1;
                r.fail += 1;
                println!(
                    "FAIL batch_send_message: 频道发送失败 {:?}",
                    out.failed_channel_ids
                );
            }
            _ => {}
        }
    } else {
        for step in [
            "send_message",
            "get_message",
            "edit_message",
            "set_reaction",
            "retract_message",
            "send_markdown_message",
            "batch_send_message",
            "set_message_slots",
        ] {
            r.skip(step, "未填 TGG_CHANNEL_ID");
        }
    }

    // ---- 用户与成员管理 ----
    match (community, user) {
        (Some(c), Some(u)) => {
            r.ok(
                "get_user",
                client.get_user().user_id(u).community_id(c).send().await,
            );
            let mut mute = client
                .mute_member()
                .community_id(c)
                .user_id(u)
                .duration(Duration::from_secs(60));
            if let Some(ch) = channel {
                mute = mute.channel_id(ch);
            }
            r.ok("mute_member", mute.send().await);
            r.ok(
                "unmute_member",
                client
                    .unmute_member()
                    .community_id(c)
                    .user_id(u)
                    .send()
                    .await,
            );
            // 测试成员没被封禁时返回业务错误，也算打通
            r.reachable(
                "unban_member",
                client
                    .unban_member()
                    .community_id(c)
                    .user_id(u)
                    .send()
                    .await,
            );
            match role {
                Some(ro) => {
                    r.ok(
                        "update_member_roles(add)",
                        client
                            .update_member_roles()
                            .community_id(c)
                            .member_id(u)
                            .add_role(ro)
                            .send()
                            .await,
                    );
                    r.ok(
                        "update_member_roles(remove)",
                        client
                            .update_member_roles()
                            .community_id(c)
                            .member_id(u)
                            .remove_role(ro)
                            .send()
                            .await,
                    );
                }
                None => r.skip("update_member_roles", "未填 TGG_ROLE_ID"),
            }
            r.ok(
                "set_user_card",
                client
                    .set_user_card()
                    .user_id(u)
                    .community_id(c)
                    .card(UserCard::new("SDK 冒烟测试").lower("稍后删除"))
                    .send()
                    .await,
            );
            r.ok(
                "delete_user_card",
                client
                    .delete_user_card()
                    .user_id(u)
                    .community_id(c)
                    .send()
                    .await,
            );
        }
        _ => {
            for step in [
                "get_user",
                "mute_member",
                "unmute_member",
                "unban_member",
                "update_member_roles",
                "set_user_card",
                "delete_user_card",
            ] {
                r.skip(step, "未填 TGG_COMMUNITY_ID 或 TGG_USER_ID");
            }
        }
    }

    // ---- 链接频道（会留下痕迹） ----
    match community {
        Some(c) if env_flag("TGG_SMOKE_CREATE_CHANNEL") => {
            let created = r.ok(
                "create_link_channel",
                client
                    .create_link_channel()
                    .community_id(c)
                    .name("sdk-smoke")
                    .link("https://example.com")
                    .send()
                    .await,
            );
            if let Some(created) = created {
                r.ok(
                    "update_link_channel",
                    client
                        .update_link_channel()
                        .community_id(c)
                        .channel_id(created.channel_id)
                        .link("https://example.com/updated")
                        .send()
                        .await,
                );
                println!(
                    "     请手动删除链接频道 sdk-smoke（{}）",
                    created.channel_id
                );
            }
        }
        _ => {
            r.skip("create_link_channel", "TGG_SMOKE_CREATE_CHANNEL 未设为 1");
            r.skip("update_link_channel", "TGG_SMOKE_CREATE_CHANNEL 未设为 1");
        }
    }

    // ---- 斜杠命令 ----
    if env_flag("TGG_SMOKE_COMMANDS") {
        r.ok(
            "install_commands",
            client
                .install_commands()
                .bot_id(me.bot_id)
                .command(
                    Command::new("sdk_smoke", CommandType::ApplicationCommand)
                        .description("SDK 冒烟测试"),
                )
                .send()
                .await,
        );
    } else {
        r.skip(
            "install_commands",
            "TGG_SMOKE_COMMANDS 未设为 1（覆盖式，会清掉现有命令）",
        );
    }
    // 不存在的命令 ID 返回「命令不存在」也算打通，不会改动任何命令
    let command_id = CommandId::new(env_id("TGG_COMMAND_ID").unwrap_or(1));
    let has_real_command = env_id("TGG_COMMAND_ID").is_some();
    if has_real_command {
        r.skip(
            "update_command / delete_command",
            "填了真实 TGG_COMMAND_ID，为避免误删不执行",
        );
    } else {
        r.reachable(
            "update_command",
            client
                .update_command()
                .bot_id(me.bot_id)
                .command_id(command_id)
                .command(
                    Command::new("sdk_smoke", CommandType::ApplicationCommand).description("x"),
                )
                .send()
                .await,
        );
        r.reachable(
            "delete_command",
            client
                .delete_command()
                .bot_id(me.bot_id)
                .command_id(command_id)
                .send()
                .await,
        );
    }

    // ---- 推送结果 ----
    if let Some(task) = push {
        println!("\n等待推送收集结束（最多 {push_wait} 秒）…");
        match task.await? {
            Ok(events) => {
                r.pass += 1;
                let messages = events
                    .iter()
                    .filter(|e| matches!(e, Event::Message(_)))
                    .count();
                println!(
                    "PASS push.stream: 期间连接正常，收到 {} 个事件（其中消息 {messages} 条）",
                    events.len()
                );
                if events.is_empty() {
                    println!("     没收到任何事件：如果你在频道里发过消息，请检查推送是否开启、Bot 是否在该频道");
                }
            }
            Err(err) => {
                r.fail += 1;
                println!("FAIL push.stream: {err}");
            }
        }
    }

    println!("\n汇总：PASS {}  FAIL {}  SKIP {}", r.pass, r.fail, r.skip);
    if r.fail > 0 {
        std::process::exit(1);
    }
    Ok(())
}
