//! Call every API against a real environment. Parameters are in `smoke.env.example`. Run it with `scripts/smoke.sh rust`.
//!
//! Each step prints PASS / FAIL / SKIP, then a summary. The exit code is 1 when any step fails.
//! A "reachable" step only checks routing, auth, and parsing: success or that API's own service
//! error both pass. Shared errors (auth, rate limit, network, decode failure) fail the step.

use std::fmt::Debug;
use std::time::Duration;

use tgg_open_sdk::model::{Attachment, Command, CommandType, UserCard};
use tgg_open_sdk::push::{Event, PushFilter};
use tgg_open_sdk::{
    ChannelId, Client, CommandId, CommunityId, MessageId, RoleId, SdkError, UserId,
};

#[derive(Default)]
struct Report {
    pass: u32,
    fail: u32,
    skip: u32,
}

impl Report {
    /// Must succeed.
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

    /// Success, or this API's own service error, both count as reachable.
    fn reachable<T: Debug, E: Debug>(&mut self, step: &str, result: Result<T, SdkError<E>>) {
        match result {
            Ok(value) => {
                self.pass += 1;
                println!("PASS {step}: {}", short(&value));
            }
            Err(SdkError::Service(err)) => {
                self.pass += 1;
                println!("PASS {step}: service error {err:?} (API is reachable)");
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
            eprintln!("{name}={raw} is not a number; treating it as unset");
            None
        }
    }
}

/// A small PNG to upload.
fn smoke_image() -> Vec<u8> {
    let image = image::RgbImage::from_fn(64, 64, |x, y| {
        image::Rgb([(x * 4) as u8, (y * 4) as u8, 160])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("encoding a PNG in memory cannot fail");
    bytes.into_inner()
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
    let circle = env_id("TGG_CIRCLE_ID").map(ChannelId::new);
    let push_wait = env_id("TGG_SMOKE_PUSH_WAIT").unwrap_or(60);
    let mut r = Report::default();

    // ---- Bot ----
    let Some(me) = r.ok("get_me", client.get_me().send().await) else {
        println!(
            "\nget_me failed. The token or the service URL is wrong. Later steps will not run."
        );
        std::process::exit(1);
    };

    // ---- Push: connect first so messages and events from later steps can be received ----
    let push = match client.push().filter(PushFilter::All).connect().await {
        Ok(mut stream) => {
            r.pass += 1;
            println!(
                "PASS push.connect: connected, collecting events for the next {push_wait} seconds"
            );
            println!(
                "     (you can send a message by hand in the test channel to confirm it arrives)"
            );
            Some(tokio::spawn(async move {
                let mut events = Vec::new();
                let deadline = tokio::time::sleep(Duration::from_secs(push_wait));
                tokio::pin!(deadline);
                loop {
                    tokio::select! {
                        _ = &mut deadline => break,
                        item = stream.next() => match item {
                            Some(Ok(event)) => {
                                println!("     push received: {}", short(&event));
                                events.push(event);
                            }
                            Some(Err(err)) => return Err(format!("{err:?}")),
                            None => return Err("push stream ended unexpectedly".to_string()),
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

    // ---- Community ----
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
            None => r.skip("list_role_members", "TGG_ROLE_ID is unset"),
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
            r.skip(step, "TGG_COMMUNITY_ID is unset");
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

    // ---- Messages ----
    if let Some(ch) = channel {
        let sent = r.ok(
            "send_message",
            client
                .send_message()
                .channel_id(ch)
                .content("SDK smoke test: text message (retracted shortly)")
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
                    .content("SDK smoke test: text message (edited, retracted shortly)")
                    .send()
                    .await,
            );
            // Slots are recorded per message and member, for any message type. This text message
            // is used when no card message was given. The server rejects a message that already
            // has reactions, so this runs before set_reaction.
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
                _ => r.skip("set_message_slots", "TGG_USER_ID is unset"),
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
                r.skip(step, "send_message failed");
            }
        }

        let md = r.ok(
            "send_markdown_message",
            client
                .send_markdown_message()
                .channel_id(ch)
                .title("SDK smoke test")
                .content("**Markdown** message (retracted shortly)")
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
                .content("SDK smoke test: batch send (this API returns no message ID; delete it by hand)")
                .send()
                .await,
        ) {
            Some(out) if !out.failed_channel_ids.is_empty() => {
                r.pass -= 1;
                r.fail += 1;
                println!(
                    "FAIL batch_send_message: channel send failed {:?}",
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
            r.skip(step, "TGG_CHANNEL_ID is unset");
        }
    }

    // ---- Users and member management ----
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
            // A service error when the test member is not banned still counts as reachable.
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
                None => r.skip("update_member_roles", "TGG_ROLE_ID is unset"),
            }
            r.ok(
                "set_user_card",
                client
                    .set_user_card()
                    .user_id(u)
                    .community_id(c)
                    .card(UserCard::new("SDK smoke test").lower("deleted shortly"))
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
                r.skip(step, "TGG_COMMUNITY_ID or TGG_USER_ID is unset");
            }
        }
    }

    // ---- Link channel (leaves a trace) ----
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
                    "     delete the link channel sdk-smoke ({}) by hand",
                    created.channel_id
                );
            }
        }
        _ => {
            r.skip("create_link_channel", "TGG_SMOKE_CREATE_CHANNEL is not 1");
            r.skip("update_link_channel", "TGG_SMOKE_CREATE_CHANNEL is not 1");
        }
    }

    // ---- Circles ----
    match circle {
        Some(circle) => {
            r.ok(
                "list_topics",
                client.list_topics().circle_id(circle).send().await,
            );
            if env_flag("TGG_SMOKE_CIRCLE") {
                let image = smoke_image();
                let uploaded = r.ok(
                    "upload_image",
                    client.upload_image().image(image.clone()).send().await,
                );
                match uploaded
                    .map(|uploaded| Attachment::from_image_bytes(uploaded.best_url(), &image))
                {
                    Some(Ok(picture)) => {
                        let post = r.ok(
                            "create_post",
                            client
                                .create_post()
                                .circle_id(circle)
                                .title("sdk-smoke")
                                .content("tgg-open-sdk smoke post")
                                .cover(picture.clone())
                                .attachment(picture)
                                .send()
                                .await,
                        );
                        if let Some(post) = post {
                            println!(
                                "     there is no delete API for posts; delete post {} by hand",
                                post.post_id
                            );
                        }
                    }
                    Some(Err(err)) => {
                        r.fail += 1;
                        println!("FAIL create_post: building the attachment failed: {err:?}");
                    }
                    None => r.skip("create_post", "upload_image failed"),
                }
            } else {
                r.skip("upload_image", "TGG_SMOKE_CIRCLE is not 1");
                r.skip("create_post", "TGG_SMOKE_CIRCLE is not 1");
            }
        }
        None => {
            for step in ["list_topics", "upload_image", "create_post"] {
                r.skip(step, "TGG_CIRCLE_ID is unset");
            }
        }
    }

    // ---- Slash commands ----
    if env_flag("TGG_SMOKE_COMMANDS") {
        r.ok(
            "install_commands",
            client
                .install_commands()
                .bot_id(me.bot_id)
                .command(
                    Command::new("sdk_smoke", CommandType::ApplicationCommand)
                        .description("SDK smoke test"),
                )
                .send()
                .await,
        );
    } else {
        r.skip(
            "install_commands",
            "TGG_SMOKE_COMMANDS is not 1 (full replace; it wipes existing commands)",
        );
    }
    // A missing command ID that returns "command not found" still counts as reachable and changes nothing.
    let command_id = CommandId::new(env_id("TGG_COMMAND_ID").unwrap_or(1));
    let has_real_command = env_id("TGG_COMMAND_ID").is_some();
    if has_real_command {
        r.skip(
            "update_command / delete_command",
            "a real TGG_COMMAND_ID is set; skipped so it is not deleted by mistake",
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

    // ---- Push result ----
    if let Some(task) = push {
        println!("\nwaiting for push collection to finish (up to {push_wait} seconds)...");
        match task.await? {
            Ok(events) => {
                r.pass += 1;
                let messages = events
                    .iter()
                    .filter(|e| matches!(e, Event::Message(_)))
                    .count();
                println!(
                    "PASS push.stream: the connection stayed up and received {} events ({messages} messages)",
                    events.len()
                );
                if events.is_empty() {
                    println!("     no events arrived. If you posted in the channel, check that push is enabled and the bot is in that channel");
                }
            }
            Err(err) => {
                r.fail += 1;
                println!("FAIL push.stream: {err}");
            }
        }
    }

    println!(
        "\nsummary: PASS {}  FAIL {}  SKIP {}",
        r.pass, r.fail, r.skip
    );
    if r.fail > 0 {
        std::process::exit(1);
    }
    Ok(())
}
