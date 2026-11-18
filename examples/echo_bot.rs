//! A bot that replies automatically when it receives a message.
//!
//! ```sh
//! TGG_BOT_TOKEN=xxx cargo run --example echo_bot
//! ```

use teamgaga_bot::push::{Event, PushFilter};
use teamgaga_bot::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create one Client for the whole process. Clones share the same connection pool.
    let client = Client::from_env()?;
    let me = client.get_me().send().await?;
    println!("logged in as {} ({})", me.name, me.bot_id);

    let mut stream = client.push().filter(PushFilter::Messages).connect().await?;
    while let Some(item) = stream.next().await {
        match item? {
            Event::Message(message) => {
                // Do not reply to messages from this bot (or any other bot), or the replies loop forever.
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
                // Messages sent while disconnected are not replayed by the SDK.
                eprintln!("connection lost ({reason}), reconnect #{attempt} in {delay:?}");
            }
            Event::Reconnected => eprintln!("reconnected"),
            _ => {}
        }
    }
    Ok(())
}
