//! Send a Markdown message.
//!
//! ```sh
//! TGG_BOT_TOKEN=xxx cargo run --example send_markdown -- <channel_id>
//! ```

use tgg_open_sdk::{ChannelId, Client};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let channel_id: ChannelId = std::env::args()
        .nth(1)
        .ok_or("usage: send_markdown <channel_id>")?
        .parse()?;

    let client = Client::from_env()?;
    // The dialect matches Discord: bold is only **text**, __text__ is underline,
    // and a single newline is a line break.
    let content = "\
## This week's event
**Signup deadline**: Friday 20:00
- Check in for points
- Invite a friend for an extra +50
> Details: <#123456>";

    let sent = client
        .send_markdown_message()
        .channel_id(channel_id)
        .title("Event notice")
        .content(content)
        .send()
        .await?;
    println!("sent message {}", sent.message_id);
    Ok(())
}
