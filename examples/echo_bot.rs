//! 收到消息自动回复的 Bot。
//!
//! ```sh
//! TGG_BOT_TOKEN=xxx cargo run --example echo_bot
//! ```

use teamgaga_bot::push::{Event, PushFilter};
use teamgaga_bot::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 全局只创建一个 Client，克隆出去共享同一个连接池
    let client = Client::from_env()?;
    let me = client.get_me().send().await?;
    println!("logged in as {} ({})", me.name, me.bot_id);

    let mut stream = client.push().filter(PushFilter::Messages).connect().await?;
    while let Some(item) = stream.next().await {
        match item? {
            Event::Message(message) => {
                // 不回复 Bot 自己（以及其它 Bot）发的消息，避免死循环
                let from_bot = message.author.as_ref().and_then(|a| a.bot).unwrap_or(false);
                if from_bot || message.user_id.get() == me.bot_id.get() {
                    continue;
                }
                let Some(content) = message.content.filter(|c| !c.is_empty()) else {
                    continue;
                };
                let client = client.clone();
                tokio::spawn(async move {
                    let result = client
                        .send_message()
                        .channel_id(message.channel_id)
                        .content(format!("echo: {content}"))
                        .quote(message.message_id)
                        .send()
                        .await;
                    if let Err(err) = result {
                        eprintln!("reply failed: {err}");
                    }
                });
            }
            Event::Reconnecting {
                attempt,
                delay,
                reason,
            } => {
                // 断线期间的消息不会补发
                eprintln!("connection lost ({reason}), reconnect #{attempt} in {delay:?}");
            }
            Event::Reconnected => eprintln!("reconnected"),
            _ => {}
        }
    }
    Ok(())
}
