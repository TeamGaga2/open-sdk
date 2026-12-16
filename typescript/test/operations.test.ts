/**
 * Success and failure cases for each API, checked against the tgg-open route table's path,
 * method, and body.
 */
import {
  BuildError,
  ChannelType,
  type Client,
  CommandOptionType,
  CommandType,
  DecodeError,
  InviteCodeState,
  MessageType,
  RateLimitedError,
  ServiceError,
  ServiceErrorKind,
  UnauthorizedError,
  VisibleLevel,
} from "@teamgaga/open-sdk";
import { describe, expect, it } from "vitest";
import { FakeServer, fail, ok } from "./helpers.js";

const [C, CH, M, U, BOT, ROLE] = [9, 1, 2, 7, 20, 3];
type Call = (client: Client) => Promise<unknown>;

const USER = { user_id: "7", username: "u", nickname: "n" };

interface Route {
  name: string;
  call: Call;
  method: string;
  path: string;
  query?: Record<string, string>;
  body?: unknown;
  data: unknown;
  expected: unknown;
}

// ---------------------------------------------------------------------------
// Request shape: method, path, query, body; and how the response is parsed.
// ---------------------------------------------------------------------------

const ROUTES: Route[] = [
  {
    name: "getMe",
    call: (c) => c.getMe(),
    method: "GET",
    path: "/v1/me",
    data: { bot_id: "20", name: "b", token: "secret", permissions: "8", privacy_mode: 1 },
    expected: expect.objectContaining({
      botId: "20",
      permissions: 8n,
      privacyMode: 1,
      botType: 0,
      createdAt: 0,
    }),
  },
  {
    name: "getUser",
    call: (c) => c.getUser({ userId: U, communityId: C }),
    method: "GET",
    path: "/v1/users/7",
    query: { community_id: "9" },
    data: { ...USER, joined_at: 100, community_joined_at: 200, bot: 1, role_ids: ["3"] },
    expected: expect.objectContaining({
      registeredAt: 100,
      communityJoinedAt: 200,
      isBot: true,
      roleIds: ["3"],
    }),
  },
  {
    name: "setUserCard",
    call: (c) =>
      c.setUserCard({
        userId: U,
        communityId: C,
        card: {
          upper: "Level 30",
          lower: "Top 1%",
          image: {
            url: "https://x/i.png",
            fileName: "i.png",
            contentType: "image/png",
            size: 10,
            width: 1,
            height: 2,
          },
          secondary: [{ upper: "Rank", lower: "Gold" }],
        },
        providerUserId: "p1",
      }),
    method: "POST",
    path: "/v1/users/7/cards",
    body: {
      community_id: "9",
      data: {
        primary: {
          upper: "Level 30",
          lower: "Top 1%",
          image: {
            file_name: "i.png",
            size: 10,
            url: "https://x/i.png",
            width: 1,
            height: 2,
            content_type: "image/png",
          },
        },
        secondary: [{ upper: "Rank", lower: "Gold" }],
      },
      provider_user_id: "p1",
    },
    data: null,
    expected: undefined,
  },
  {
    name: "deleteUserCard",
    call: (c) => c.deleteUserCard({ userId: U, communityId: C }),
    method: "DELETE",
    path: "/v1/users/7/cards",
    query: { community_id: "9" },
    data: null,
    expected: undefined,
  },
  {
    name: "listChannels",
    call: (c) => c.listChannels({ communityId: C }),
    method: "GET",
    path: "/v1/communities/9/channels",
    data: [
      {
        channel_id: "1",
        community_id: "9",
        parent_id: "0",
        name: "general",
        type: 13,
        link: "https://x",
      },
    ],
    expected: [
      expect.objectContaining({ channelType: ChannelType.Link, parentId: "0", position: 0 }),
    ],
  },
  {
    name: "listChannels(null)",
    call: (c) => c.listChannels({ communityId: C }),
    method: "GET",
    path: "/v1/communities/9/channels",
    data: null,
    expected: [],
  },
  {
    name: "createLinkChannel",
    call: (c) =>
      c.createLinkChannel({
        communityId: C,
        name: "  docs ",
        link: " https://x.com ",
        parentId: 5,
      }),
    method: "POST",
    path: "/v1/communities/9/channels",
    body: { name: "docs", link: "https://x.com", parent_id: "5" },
    data: { channel_id: "44" },
    expected: { channelId: "44" },
  },
  {
    name: "updateLinkChannel",
    call: (c) => c.updateLinkChannel({ communityId: C, channelId: CH, link: "teamgaga://x" }),
    method: "PATCH",
    path: "/v1/communities/9/channels/1",
    body: { link: "teamgaga://x" },
    data: null,
    expected: undefined,
  },
  {
    name: "getCommunity",
    call: (c) => c.getCommunity({ communityId: C }),
    method: "GET",
    path: "/v1/communities/9",
    data: { community_id: "9", owner_id: "7", name: "c", private: true },
    expected: expect.objectContaining({ ownerId: "7", private: true, icon: "" }),
  },
  {
    name: "getMemberCount",
    call: (c) => c.getMemberCount({ communityId: C }),
    method: "GET",
    path: "/v1/communities/9/members/count",
    data: 42,
    expected: 42,
  },
  {
    name: "getMemberCount(negative)",
    call: (c) => c.getMemberCount({ communityId: C }),
    method: "GET",
    path: "/v1/communities/9/members/count",
    data: -1,
    expected: 0,
  },
  {
    name: "getCommunityOwner",
    call: (c) => c.getCommunityOwner({ communityId: C }),
    method: "GET",
    path: "/v1/communities/9/owner",
    data: "7",
    expected: "7",
  },
  {
    name: "listMembers",
    call: (c) => c.listMembers({ communityId: C, page: 2, limit: 50, keyword: "yu" }),
    method: "GET",
    path: "/v1/communities/9/members",
    query: { limit: "50", after: "2", keyword: "yu" },
    data: [USER],
    expected: [expect.objectContaining({ userId: "7" })],
  },
  {
    name: "listMembers(defaults)",
    call: (c) => c.listMembers({ communityId: C }),
    method: "GET",
    path: "/v1/communities/9/members",
    data: null,
    expected: [],
  },
  {
    name: "listRoles",
    call: (c) => c.listRoles({ communityId: C }),
    method: "GET",
    path: "/v1/communities/9/roles",
    data: [{ community_id: "9", role_id: "3", name: "r", permissions: -1 }],
    expected: [expect.objectContaining({ permissions: (1n << 64n) - 1n })],
  },
  {
    name: "listRoleMembers",
    call: (c) => c.listRoleMembers({ communityId: C, roleId: ROLE, after: U, limit: 50 }),
    method: "GET",
    path: "/v1/communities/9/roles/3/members",
    query: { limit: "50", after: "7" },
    data: [USER],
    expected: [expect.objectContaining({ userId: "7" })],
  },
  {
    name: "updateMemberRoles",
    call: (c) => c.updateMemberRoles({ communityId: C, memberId: U, add: [3, 4], remove: [5] }),
    method: "PATCH",
    path: "/v1/communities/9/roles",
    body: { member_id: "7", add_role_ids: ["3", "4"], del_role_ids: ["5"] },
    data: null,
    expected: undefined,
  },
  {
    name: "unbanMember",
    call: (c) => c.unbanMember({ communityId: C, userId: U }),
    method: "DELETE",
    path: "/v1/communities/9/ban",
    query: { user_id: "7" },
    data: null,
    expected: undefined,
  },
  {
    name: "muteMember",
    call: (c) => c.muteMember({ communityId: C, userId: U, durationSecs: 60.9, channelId: CH }),
    method: "POST",
    path: "/v1/communities/9/members/7/mute",
    body: { mute_time: 60, channel_id: "1" },
    data: null,
    expected: undefined,
  },
  {
    name: "unmuteMember",
    call: (c) => c.unmuteMember({ communityId: C, userId: U }),
    method: "DELETE",
    path: "/v1/communities/9/members/7/mute",
    data: null,
    expected: undefined,
  },
  {
    name: "getInviteCodeStatus",
    call: (c) => c.getInviteCodeStatus({ code: "abc-1_X" }),
    method: "GET",
    path: "/v1/invite-codes/abc-1_X",
    data: { status: "valid", community_id: "9", inviter_id: "7", expires_at: null },
    expected: {
      status: InviteCodeState.Valid,
      communityId: "9",
      inviterId: "7",
      expiresAt: undefined,
    },
  },
  {
    name: "getInviteCodeStatus(unknown state)",
    call: (c) => c.getInviteCodeStatus({ code: "abc" }),
    method: "GET",
    path: "/v1/invite-codes/abc",
    data: { status: "paused" },
    expected: expect.objectContaining({ status: "paused" }),
  },
  {
    name: "sendMessage",
    call: (c) =>
      c.sendMessage({
        channelId: CH,
        content: "hi",
        attachments: [{ filename: "a.png", url: "https://x/a.png", size: 3, width: 1, height: 2 }],
        ephemeralTo: [U],
        allowUserReactions: true,
        reactions: ["👍"],
        messageType: MessageType.RichText,
        quote: M,
        nonce: 99,
      }),
    method: "POST",
    path: "/v1/messages",
    body: {
      channel_id: "1",
      content: "hi",
      attachments: [{ filename: "a.png", url: "https://x/a.png", size: 3, width: 1, height: 2 }],
      ephemeral: true,
      user_ids: ["7"],
      disable_reactions: false,
      reactions: [{ name: "👍" }],
      type: 7,
      quote_id: "2",
      nonce: "99",
    },
    data: { message_id: "123" },
    expected: { messageId: "123" },
  },
  {
    name: "sendMessage(minimal)",
    call: (c) => c.sendMessage({ channelId: CH, content: "hi" }),
    method: "POST",
    path: "/v1/messages",
    body: { channel_id: "1", content: "hi" },
    data: { message_id: 5 },
    expected: { messageId: "5" },
  },
  {
    name: "sendMarkdownMessage",
    call: (c) =>
      c.sendMarkdownMessage({
        channelId: CH,
        content: "**hi**",
        title: "T",
        ephemeralTo: [U],
        quote: M,
        nonce: -3n,
      }),
    method: "POST",
    path: "/v1/md_messages",
    body: {
      channel_id: "1",
      content: "**hi**",
      title: "T",
      ephemeral: true,
      user_ids: ["7"],
      quote_id: "2",
      nonce: "-3",
    },
    data: { message_id: "124" },
    expected: { messageId: "124" },
  },
  {
    name: "batchSendMessage",
    call: (c) => c.batchSendMessage({ channelIds: [1, 4], content: "hi" }),
    method: "POST",
    path: "/v1/messages/batch",
    body: { items: [{ content: "hi", channel_ids: ["1", "4"] }] },
    data: ["4"],
    expected: { failedChannelIds: ["4"] },
  },
  {
    name: "getMessage",
    call: (c) => c.getMessage({ channelId: CH, messageId: M }),
    method: "GET",
    path: "/v1/channels/1/messages/2",
    data: { message_id: "2", channel_id: "1", author_id: "7", type: 0, content: "x" },
    expected: {
      messageId: "2",
      channelId: "1",
      authorId: "7",
      messageType: 0,
      communityId: undefined,
      content: "x",
      isUpdated: false,
    },
  },
  {
    name: "editMessage",
    call: (c) =>
      c.editMessage({
        channelId: CH,
        messageId: M,
        content: "new",
        attachments: [{ filename: "f", url: "u", size: 1 }],
      }),
    method: "PATCH",
    path: "/v1/messages/2",
    body: { channel_id: "1", content: "new", attachments: [{ filename: "f", url: "u", size: 1 }] },
    data: null,
    expected: undefined,
  },
  {
    name: "retractMessage",
    call: (c) => c.retractMessage({ channelId: CH, messageId: M }),
    method: "DELETE",
    path: "/v1/channels/1/messages/2",
    data: null,
    expected: undefined,
  },
  {
    name: "setReaction",
    call: (c) => c.setReaction({ channelId: CH, messageId: M, name: "👍", enabled: false }),
    method: "PATCH",
    path: "/v1/channels/1/messages/2/reaction",
    body: { name: "👍", enable: false },
    data: null,
    expected: undefined,
  },
  {
    name: "setMessageSlots",
    call: (c) =>
      c.setMessageSlots({ channelId: CH, messageId: M, memberId: U, slots: ["count_1", "user_2"] }),
    method: "POST",
    path: "/v1/messages/keys",
    body: { keys: ["count_1", "user_2"], member_id: "7", message_id: "2", channel_id: "1" },
    data: null,
    expected: undefined,
  },
  {
    name: "installCommands",
    call: (c) =>
      c.installCommands({
        botId: BOT,
        commands: [
          {
            name: "roll",
            commandType: CommandType.ApplicationCommand,
            description: "Roll a die",
            visibleLevel: VisibleLevel.Community,
            options: [
              {
                name: "sides",
                optionType: CommandOptionType.Integer,
                required: true,
                choices: [{ name: "Six-sided", value: 6 }],
              },
            ],
          },
          {
            name: "web",
            commandType: CommandType.H5,
            commandId: 8,
            content: { url: "https://x.com" },
          },
        ],
      }),
    method: "PUT",
    path: "/v1/apps/20/commands",
    body: [
      {
        name: "roll",
        description: "Roll a die",
        visible_level: 3,
        type: 3,
        options: [
          {
            name: "sides",
            description: null,
            type: 4,
            required: true,
            choices: [{ name: "Six-sided", value: 6 }],
          },
        ],
      },
      {
        name: "web",
        description: null,
        visible_level: 0,
        type: 1,
        command_id: "8",
        content: { url: "https://x.com" },
      },
    ],
    data: null,
    expected: undefined,
  },
  {
    name: "updateCommand",
    call: (c) =>
      c.updateCommand({
        botId: BOT,
        commandId: 8,
        command: { name: "roll", commandType: CommandType.H5, pin: 5 },
      }),
    method: "PATCH",
    path: "/v1/apps/20/commands",
    body: {
      name: "roll",
      description: null,
      visible_level: 0,
      type: 1,
      command_id: "8",
      pin: 5,
    },
    data: null,
    expected: undefined,
  },
  {
    name: "deleteCommand",
    call: (c) => c.deleteCommand({ botId: BOT, commandId: 8 }),
    method: "DELETE",
    path: "/v1/apps/20/commands/8",
    data: null,
    expected: undefined,
  },
];

describe("routes", () => {
  it.each(ROUTES.map((r) => [r.name, r] as const))("%s", async (_name, route) => {
    const server = new FakeServer();
    server.respond = () => ok(route.data);
    const result = await route.call(server.client());
    const request = server.last;
    expect(request.method).toBe(route.method);
    expect(request.url.pathname).toBe(`/api/bot${route.path}`);
    expect(Object.fromEntries(request.url.searchParams)).toEqual(route.query ?? {});
    if (route.body === undefined) {
      expect(request.body).toBe("");
    } else {
      expect(server.lastJson()).toEqual(route.body);
      expect(request.headers.get("content-type")).toBe("application/json");
    }
    expect(result).toEqual(route.expected);
  });

  it("covers every API", async () => {
    const { Client } = await import("@teamgaga/open-sdk");
    const methods = Object.getOwnPropertyNames(Client.prototype).filter(
      (name) => name !== "constructor" && name !== "push" && name !== "toString",
    );
    // The image and circle methods are covered in circle.test.ts.
    const elsewhere = ["uploadImage", "attachmentFromUrl", "listTopics", "createPost"];
    const covered = new Set([...ROUTES.map((r) => r.name.split("(")[0]), ...elsewhere]);
    expect(new Set(methods)).toEqual(covered);
    expect(methods).toHaveLength(33);
  });
});

// ---------------------------------------------------------------------------
// Service codes: each API names the reasons known to occur; the rest stay unnamed.
// ---------------------------------------------------------------------------

const K = ServiceErrorKind;

const SERVICE_ERRORS: [string, Call, number, ServiceErrorKind | null][] = [
  ["getMe", (c) => c.getMe(), 1009, null],
  ["getUser", (c) => c.getUser({ userId: U }), 1009, null],
  [
    "setUserCard",
    (c) => c.setUserCard({ userId: U, communityId: C, card: { upper: "x" } }),
    1003,
    K.InvalidCard,
  ],
  [
    "setUserCard",
    (c) => c.setUserCard({ userId: U, communityId: C, card: { upper: "x" } }),
    1200,
    K.PermissionDenied,
  ],
  [
    "deleteUserCard",
    (c) => c.deleteUserCard({ userId: U, communityId: C }),
    1003,
    K.InvalidRequest,
  ],
  ["getCommunity", (c) => c.getCommunity({ communityId: C }), 0, null],
  ["getCommunityOwner", (c) => c.getCommunityOwner({ communityId: C }), 1004, null],
  ["listMembers", (c) => c.listMembers({ communityId: C }), 1010, K.SearchUnavailable],
  [
    "updateMemberRoles",
    (c) => c.updateMemberRoles({ communityId: C, memberId: U, add: [3] }),
    1200,
    K.PermissionDenied,
  ],
  [
    "muteMember",
    (c) => c.muteMember({ communityId: C, userId: U, durationSecs: 60 }),
    1200,
    K.PermissionDenied,
  ],
  ["unmuteMember", (c) => c.unmuteMember({ communityId: C, userId: U }), 1200, K.PermissionDenied],
  ["unbanMember", (c) => c.unbanMember({ communityId: C, userId: U }), 1004, null],
  [
    "createLinkChannel",
    (c) => c.createLinkChannel({ communityId: C, name: "n", link: "https://x" }),
    1200,
    K.PermissionDenied,
  ],
  [
    "updateLinkChannel",
    (c) => c.updateLinkChannel({ communityId: C, channelId: CH, link: "https://x" }),
    1002,
    K.ChannelNotFound,
  ],
  ["getMessage", (c) => c.getMessage({ channelId: CH, messageId: M }), 1002, K.NotFound],
  ["getMessage", (c) => c.getMessage({ channelId: CH, messageId: M }), 1212, K.BotBanned],
  ["getMessage", (c) => c.getMessage({ channelId: CH, messageId: M }), 2402, K.UnknownChannelType],
  ["getMessage", (c) => c.getMessage({ channelId: CH, messageId: M }), 1119, K.UserLogoff],
  ["editMessage", (c) => c.editMessage({ channelId: CH, messageId: M, content: "x" }), 1009, null],
  ["setReaction", (c) => c.setReaction({ channelId: CH, messageId: M, name: "x" }), 1002, null],
  [
    "setMessageSlots",
    (c) => c.setMessageSlots({ channelId: CH, messageId: M, memberId: U, slots: ["x_1"] }),
    2403,
    K.MessageNotFound,
  ],
  [
    "setMessageSlots",
    (c) => c.setMessageSlots({ channelId: CH, messageId: M, memberId: U, slots: ["x_1"] }),
    2405,
    K.Blocked,
  ],
  [
    "installCommands",
    (c) => c.installCommands({ botId: BOT, commands: [] }),
    1200,
    K.PermissionDenied,
  ],
  [
    "updateCommand",
    (c) =>
      c.updateCommand({
        botId: BOT,
        commandId: 8,
        command: { name: "x", commandType: CommandType.H5 },
      }),
    1002,
    K.CommandNotFound,
  ],
  ["deleteCommand", (c) => c.deleteCommand({ botId: BOT, commandId: 8 }), 1002, K.CommandNotFound],
];

describe("service errors", () => {
  it.each(
    SERVICE_ERRORS.map(
      ([op, call, code, kind]) => [`${op}-${code}`, op, call, code, kind] as const,
    ),
  )("%s", async (_name, operation, call, code, kind) => {
    const server = new FakeServer();
    server.respond = () => fail(code);
    const err = await call(server.client()).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ServiceError);
    const service = err as ServiceError;
    expect([service.operation, service.code, service.kind]).toEqual([operation, code, kind]);
    expect(service.serverMessage).toBe(`error ${code}`);
    expect(service.retryable).toBe(false);
  });

  it.each([
    ["sendMessage", (c: Client) => c.sendMessage({ channelId: CH, content: "hi" })],
    ["sendMarkdownMessage", (c: Client) => c.sendMarkdownMessage({ channelId: CH, content: "hi" })],
  ] as const)("%s with message ID 0 is not delivered", async (_name, call) => {
    const server = new FakeServer();
    server.respond = () => ok({ message_id: "0" });
    const err = (await call(server.client()).catch((e: unknown) => e)) as ServiceError;
    expect(err).toBeInstanceOf(ServiceError);
    expect(err.kind).toBe(ServiceErrorKind.NotDelivered);
    expect(err.code).toBeNull();
  });

  it("puts shared errors first", async () => {
    const server = new FakeServer();
    const client = server.client();
    server.respond = () => new Response("Too Many Requests", { status: 429 });
    const limited = await client.getMemberCount({ communityId: C }).catch((e: unknown) => e);
    expect(limited).toBeInstanceOf(RateLimitedError);
    expect((limited as RateLimitedError).retryable).toBe(true);
    server.respond = () => fail(1103);
    await expect(client.listRoles({ communityId: C })).rejects.toBeInstanceOf(UnauthorizedError);
  });

  it("reports a missing field or bad JSON as a decode error", async () => {
    const server = new FakeServer();
    const client = server.client();
    server.respond = () => ok([{ channel_id: "1" }]);
    const missing = await client.listChannels({ communityId: C }).catch((e: unknown) => e);
    expect(missing).toBeInstanceOf(DecodeError);
    expect(String(missing)).toContain("community_id");

    server.respond = () => new Response("not json");
    const bad = (await client
      .retractMessage({ channelId: CH, messageId: M })
      .catch((e: unknown) => e)) as DecodeError;
    expect(bad).toBeInstanceOf(DecodeError);
    expect(bad.body).toBe("not json");

    server.respond = () => ok(null);
    await expect(client.getMe()).rejects.toBeInstanceOf(DecodeError);
  });
});

// ---------------------------------------------------------------------------
// Local validation: rejected before anything is sent.
// ---------------------------------------------------------------------------

const LONG = "x".repeat(5_001);

const INVALID: [string, Call, string][] = [
  ["content too long", (c) => c.sendMessage({ channelId: CH, content: LONG }), "content"],
  ["bad channel id", (c) => c.sendMessage({ channelId: "abc", content: "x" }), "channelId"],
  ["negative id", (c) => c.getMessage({ channelId: -1, messageId: M }), "channelId"],
  ["fractional id", (c) => c.getMessage({ channelId: 1.5, messageId: M }), "channelId"],
  ["unsafe number id", (c) => c.getMessage({ channelId: 2 ** 60, messageId: M }), "channelId"],
  ["id above u64", (c) => c.getMessage({ channelId: 1n << 64n, messageId: M }), "channelId"],
  [
    "bool id",
    (c) => c.getMessage({ channelId: true as unknown as number, messageId: M }),
    "channelId",
  ],
  [
    "empty ephemeral",
    (c) => c.sendMessage({ channelId: CH, content: "x", ephemeralTo: [] }),
    "ephemeralTo",
  ],
  ["bad nonce", (c) => c.sendMessage({ channelId: CH, content: "x", nonce: 1.5 }), "nonce"],
  [
    "nonce above i64",
    (c) => c.sendMessage({ channelId: CH, content: "x", nonce: 1n << 63n }),
    "nonce",
  ],
  [
    "markdown too long",
    (c) => c.sendMarkdownMessage({ channelId: CH, content: "x".repeat(6_001) }),
    "content",
  ],
  ["no batch channels", (c) => c.batchSendMessage({ channelIds: [], content: "x" }), "channelIds"],
  [
    "channel ids as a string",
    (c) => c.batchSendMessage({ channelIds: "12" as unknown as number[], content: "x" }),
    "channelIds",
  ],
  [
    "edit too long",
    (c) => c.editMessage({ channelId: CH, messageId: M, content: LONG }),
    "content",
  ],
  [
    "no slots",
    (c) => c.setMessageSlots({ channelId: CH, messageId: M, memberId: U, slots: [] }),
    "slots",
  ],
  [
    "too many slots",
    (c) =>
      c.setMessageSlots({
        channelId: CH,
        messageId: M,
        memberId: U,
        slots: ["a_1", "a_2", "a_3", "a_4"],
      }),
    "slots",
  ],
  [
    "bad slot",
    (c) => c.setMessageSlots({ channelId: CH, messageId: M, memberId: U, slots: ["a'b_1"] }),
    "slots",
  ],
  [
    "slot index too large",
    (c) => c.setMessageSlots({ channelId: CH, messageId: M, memberId: U, slots: ["a_2147483648"] }),
    "slots",
  ],
  ["page 0", (c) => c.listMembers({ communityId: C, page: 0 }), "page"],
  [
    "role page too big",
    (c) => c.listRoleMembers({ communityId: C, roleId: ROLE, limit: 51 }),
    "limit",
  ],
  ["no roles", (c) => c.updateMemberRoles({ communityId: C, memberId: U }), "add"],
  ["mute 0s", (c) => c.muteMember({ communityId: C, userId: U, durationSecs: 0 }), "durationSecs"],
  [
    "mute 11y",
    (c) => c.muteMember({ communityId: C, userId: U, durationSecs: 11 * 365 * 24 * 3600 }),
    "durationSecs",
  ],
  ["bad invite code", (c) => c.getInviteCodeStatus({ code: "a/b" }), "code"],
  ["long invite code", (c) => c.getInviteCodeStatus({ code: "a".repeat(65) }), "code"],
  [
    "empty channel name",
    (c) => c.createLinkChannel({ communityId: C, name: "  ", link: "https://x" }),
    "name",
  ],
  [
    "http link",
    (c) => c.createLinkChannel({ communityId: C, name: "n", link: "http://x" }),
    "link",
  ],
  [
    "long link",
    (c) =>
      c.updateLinkChannel({ communityId: C, channelId: CH, link: `https://${"x".repeat(1020)}` }),
    "link",
  ],
  [
    "26 commands",
    (c) =>
      c.installCommands({
        botId: BOT,
        commands: Array.from({ length: 26 }, (_, i) => ({
          name: `c${i}`,
          commandType: CommandType.H5,
        })),
      }),
    "commands",
  ],
  [
    "options on H5",
    (c) =>
      c.installCommands({
        botId: BOT,
        commands: [
          {
            name: "web",
            commandType: CommandType.H5,
            options: [{ name: "x", optionType: CommandOptionType.String }],
          },
        ],
      }),
    "commands",
  ],
  [
    "mismatched choice",
    (c) =>
      c.updateCommand({
        botId: BOT,
        commandId: 8,
        command: {
          name: "roll",
          commandType: CommandType.ApplicationCommand,
          options: [
            {
              name: "sides",
              optionType: CommandOptionType.Integer,
              choices: [{ name: "six", value: "6" }],
            },
          ],
        },
      }),
    "command",
  ],
  [
    "bool is not an integer choice",
    (c) =>
      c.updateCommand({
        botId: BOT,
        commandId: 8,
        command: {
          name: "roll",
          commandType: CommandType.ApplicationCommand,
          options: [
            {
              name: "sides",
              optionType: CommandOptionType.Integer,
              choices: [{ name: "yes", value: true }],
            },
          ],
        },
      }),
    "command",
  ],
  [
    "empty command name",
    (c) =>
      c.installCommands({ botId: BOT, commands: [{ name: " ", commandType: CommandType.H5 }] }),
    "commands",
  ],
];

describe("local validation", () => {
  it.each(INVALID)("%s", async (_name, call, field) => {
    const server = new FakeServer();
    const client = server.client();
    let promise: Promise<unknown> | undefined;
    // Validation failures reject the promise; they never throw synchronously.
    expect(() => {
      promise = call(client);
    }).not.toThrow();
    const err = await promise?.catch((e: unknown) => e);
    expect(err).toBeInstanceOf(BuildError);
    expect((err as BuildError).field).toBe(field);
    expect(server.requests).toEqual([]);
  });

  it("accepts IDs as digit strings and bigints", async () => {
    const server = new FakeServer();
    const client = server.client();
    await client.retractMessage({ channelId: "94821959711330304", messageId: 2n });
    expect(server.last.url.pathname).toBe("/api/bot/v1/channels/94821959711330304/messages/2");
    await client.retractMessage({ channelId: "007", messageId: 18446744073709551615n });
    expect(server.last.url.pathname).toBe("/api/bot/v1/channels/7/messages/18446744073709551615");
  });

  it("counts characters, not UTF-16 code units", async () => {
    const server = new FakeServer();
    server.respond = () => ok({ message_id: "1" });
    await server.client().sendMessage({ channelId: CH, content: "😀".repeat(5_000) });
    expect(server.requests).toHaveLength(1);
  });
});
