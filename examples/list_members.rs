//! Page through community members. The SDK fetches one page at a time; you control paging.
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
            // Community members: page by number, starting at 1. A page shorter than
            // the page size is the last page. Order is unstable, so members who join
            // or leave while you page can be repeated or skipped.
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
            // Role members: page by cursor, passing the last member ID of the previous page.
            // Stop only on an empty page. A short page does not mean you are done.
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
