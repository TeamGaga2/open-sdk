//! 分页查询社区成员。SDK 只做单页查询，翻页由开发者控制。
//!
//! ```sh
//! TGG_BOT_TOKEN=xxx cargo run --example list_members -- <community_id> [role_id]
//! ```

use teamgaga_bot::{Client, CommunityId, RoleId};

const PAGE_SIZE: u32 = 50;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let community_id: CommunityId = args
        .next()
        .ok_or("usage: list_members <community_id> [role_id]")?
        .parse()?;
    let role_id: Option<RoleId> = args.next().map(|s| s.parse()).transpose()?;
    let client = Client::from_env()?;

    match role_id {
        None => {
            // 社区成员：按页码翻页，页码从 1 开始；返回数量少于每页条数即为最后一页。
            // 排序不稳定，翻页期间有成员进出时可能重复或遗漏。
            let mut page = 1;
            loop {
                let members = client
                    .list_members()
                    .community_id(community_id)
                    .page(page)
                    .limit(PAGE_SIZE)
                    .send()
                    .await?;
                for member in &members {
                    println!("{}\t{}", member.user_id, member.nickname);
                }
                if members.len() < PAGE_SIZE as usize {
                    break;
                }
                page += 1;
            }
        }
        Some(role_id) => {
            // 身份组成员：按游标翻页，传上一页最后一个成员的 ID；
            // 只能以「返回空页」判断结束，不满一页不代表已到最后。
            let mut after = None;
            loop {
                let mut request = client
                    .list_role_members()
                    .community_id(community_id)
                    .role_id(role_id)
                    .limit(PAGE_SIZE);
                if let Some(cursor) = after {
                    request = request.after(cursor);
                }
                let members = request.send().await?;
                let Some(last) = members.last() else {
                    break;
                };
                after = Some(last.user_id);
                for member in &members {
                    println!("{}\t{}", member.user_id, member.nickname);
                }
            }
        }
    }
    Ok(())
}
