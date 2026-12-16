/**
 * Page through community members. The SDK fetches one page at a time; you control paging.
 *
 * TGG_BOT_TOKEN=xxx npx tsx examples/list_members.ts <community_id> [role_id]
 */
import { Client, type UserId } from "@teamgaga/open-sdk";

const PAGE_SIZE = 50;

const [communityId, roleId] = process.argv.slice(2);
if (communityId === undefined || process.argv.length > 4) {
  console.error("usage: list_members.ts <community_id> [role_id]");
  process.exit(1);
}

const client = Client.fromEnv();

if (roleId === undefined) {
  // Community members: page by number, starting at 1. A page shorter than the page size is the
  // last page. Order is unstable, so members who join or leave while you page can be repeated
  // or skipped.
  for (let page = 1; ; page++) {
    const members = await client.listMembers({ communityId, page, limit: PAGE_SIZE });
    for (const member of members) console.log(`${member.userId}\t${member.nickname}`);
    if (members.length < PAGE_SIZE) break;
  }
} else {
  // Role members: page by cursor, passing the last member ID of the previous page. Stop only on
  // an empty page. A short page does not mean you are done.
  let after: UserId | undefined;
  for (;;) {
    const members = await client.listRoleMembers({ communityId, roleId, after, limit: PAGE_SIZE });
    const last = members.at(-1);
    if (last === undefined) break;
    after = last.userId;
    for (const member of members) console.log(`${member.userId}\t${member.nickname}`);
  }
}
