//! 发送一条 Markdown 消息。
//!
//! ```sh
//! TGG_BOT_TOKEN=xxx cargo run --example send_markdown -- <channel_id>
//! ```

use teamgaga_bot::{ChannelId, Client};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let channel_id: ChannelId = std::env::args()
        .nth(1)
        .ok_or("usage: send_markdown <channel_id>")?
        .parse()?;

    let client = Client::from_env()?;
    // 方言对齐 Discord：加粗只认 **文字**，__文字__ 是下划线；单个换行即换行
    let content = "\
## 本周活动
**报名截止**：周五 20:00
- 签到领积分
- 邀请好友额外 +50
> 详情见 <#123456>";

    let sent = client
        .send_markdown_message()
        .channel_id(channel_id)
        .title("活动通知")
        .content(content)
        .send()
        .await?;
    println!("sent message {}", sent.message_id);
    Ok(())
}
