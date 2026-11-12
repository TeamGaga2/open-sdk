//! 注册斜杠命令，并处理用户触发的命令事件。
//!
//! ```sh
//! TGG_BOT_TOKEN=xxx cargo run --example register_commands
//! ```

use teamgaga_bot::model::{Command, CommandOption, CommandOptionType, CommandType};
use teamgaga_bot::push::{Event, PushFilter};
use teamgaga_bot::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::from_env()?;
    // 命令接口的路径里要带应用 ID，它就是 Bot ID
    let me = client.get_me().send().await?;

    // 覆盖式安装：这里给出的就是 Bot 安装后的全部命令
    client
        .install_commands()
        .bot_id(me.bot_id)
        .command(
            Command::new("roll", CommandType::ApplicationCommand)
                .description("掷骰子")
                .option(
                    CommandOption::new("sides", CommandOptionType::Integer)
                        .description("骰子面数")
                        .choice("六面", 6i64)
                        .choice("二十面", 20i64),
                ),
        )
        .send()
        .await?;
    println!("commands installed");

    let mut stream = client.push().filter(PushFilter::Events).connect().await?;
    while let Some(item) = stream.next().await {
        if let Event::InteractionCreate(interaction) = item? {
            // data 的结构随命令而定，这里只打印出来
            println!(
                "user {:?} in channel {:?} ran a command: {}",
                interaction.user_id, interaction.channel_id, interaction.data
            );
        }
    }
    Ok(())
}
