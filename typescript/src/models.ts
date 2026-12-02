/**
 * Request and response types for the Bot APIs.
 *
 * @module
 */

import type {
  BotId,
  ChannelId,
  CommunityId,
  IdLike,
  MessageId,
  PostId,
  RoleId,
  TopicId,
  UserId,
} from "./ids.js";
import {
  asArray,
  asObject,
  boolValue,
  flagValue,
  floatValue,
  idValue,
  intValue,
  optional,
  optionalId,
  permissionsValue,
  required,
  strValue,
  withDefault,
} from "./parse.js";

// ---------------------------------------------------------------------------
// Bot
// ---------------------------------------------------------------------------

/** The bot's own profile. */
export interface Bot {
  /** Bot ID. Also the application ID (used when installing slash commands). */
  readonly botId: BotId;
  /** Name. */
  readonly name: string;
  /** Permission value (a 64-bit mask). */
  readonly permissions: bigint;
  /** TeamGaGa short ID. */
  readonly username?: string | undefined;
  /** Type: 0 tool, 1 game, 2 media. */
  readonly botType: number;
  /** Avatar. */
  readonly avatar?: string | undefined;
  /** Which messages to receive: 0 direct messages plus mentions, 1 everything. */
  readonly privacyMode: number;
  /** Creation time (Unix seconds). */
  readonly createdAt: number;
  /** Terms of service URL. */
  readonly termsOfService?: string | undefined;
  /** Privacy policy URL. */
  readonly privacyPolicy?: string | undefined;
}

/** @internal */
export function parseBot(raw: unknown): Bot {
  const d = asObject(raw, "bot");
  return {
    botId: required(d, "bot_id", idValue<BotId>),
    name: required(d, "name", strValue),
    permissions: required(d, "permissions", permissionsValue),
    username: optional(d, "username", strValue),
    botType: withDefault(d, "type", intValue, 0),
    avatar: optional(d, "avatar", strValue),
    privacyMode: withDefault(d, "privacy_mode", intValue, 0),
    createdAt: withDefault(d, "created_at", intValue, 0),
    termsOfService: optional(d, "terms_of_service", strValue),
    privacyPolicy: optional(d, "privacy_policy", strValue),
  };
}

// ---------------------------------------------------------------------------
// Community, channel, and role
// ---------------------------------------------------------------------------

/** Basic community information. */
export interface Community {
  /** Community ID. */
  readonly communityId: CommunityId;
  /** Community owner. */
  readonly ownerId: UserId;
  /** Name. */
  readonly name: string;
  /** Icon. */
  readonly icon: string;
  /** Banner image. */
  readonly bannerImage?: string | undefined;
  /** Description. */
  readonly description: string;
  /** Whether this is a private community. */
  readonly private: boolean;
  /** The bot's nickname in this community. */
  readonly nickname?: string | undefined;
}

/** @internal */
export function parseCommunity(raw: unknown): Community {
  const d = asObject(raw, "community");
  return {
    communityId: required(d, "community_id", idValue<CommunityId>),
    ownerId: required(d, "owner_id", idValue<UserId>),
    name: required(d, "name", strValue),
    icon: withDefault(d, "icon", strValue, ""),
    bannerImage: optional(d, "banner_image", strValue),
    description: withDefault(d, "description", strValue, ""),
    private: withDefault(d, "private", boolValue, false),
    nickname: optional(d, "nickname", strValue),
  };
}

/**
 * Common channel types.
 *
 * {@link Channel.channelType} keeps the raw number, so a value not listed here still compares
 * with these members.
 */
export const ChannelType = {
  /** Text channel. */
  Text: 0,
  /** Link channel. */
  Link: 13,
  /** Category. */
  Category: 127,
} as const;
export type ChannelType = (typeof ChannelType)[keyof typeof ChannelType];

/** A channel. */
export interface Channel {
  /** Channel ID. */
  readonly channelId: ChannelId;
  /** The community it belongs to. */
  readonly communityId: CommunityId;
  /** The category it belongs to. A category is also a channel. `"0"` means no category. */
  readonly parentId: ChannelId;
  /** Name. */
  readonly name: string;
  /** Channel type. Compare with {@link ChannelType}. */
  readonly channelType: number;
  /** Sort position. */
  readonly position: number;
  /** Description. */
  readonly description: string;
  /** Whether this is a private channel. */
  readonly private?: boolean | undefined;
  /** Destination link of a link channel. */
  readonly link?: string | undefined;
}

/** @internal */
export function parseChannel(raw: unknown): Channel {
  const d = asObject(raw, "channel");
  return {
    channelId: required(d, "channel_id", idValue<ChannelId>),
    communityId: required(d, "community_id", idValue<CommunityId>),
    parentId: required(d, "parent_id", idValue<ChannelId>),
    name: required(d, "name", strValue),
    channelType: required(d, "type", intValue),
    position: withDefault(d, "position", intValue, 0),
    description: withDefault(d, "description", strValue, ""),
    private: optional(d, "private", boolValue),
    link: optional(d, "link", strValue),
  };
}

/** A role. */
export interface Role {
  /** The community it belongs to. */
  readonly communityId: CommunityId;
  /** Role ID. */
  readonly roleId: RoleId;
  /** Name. */
  readonly name: string;
  /** Permission value (a 64-bit mask). */
  readonly permissions: bigint;
  /** Color (RGB). */
  readonly color: number;
  /** Whether it is shown separately in the member list. */
  readonly visible: boolean;
  /** Role type. */
  readonly roleType: number;
  /** Whether it can be mentioned. */
  readonly mentionable: boolean;
  /** Sort position. */
  readonly position: number;
}

/** @internal */
export function parseRole(raw: unknown): Role {
  const d = asObject(raw, "role");
  return {
    communityId: required(d, "community_id", idValue<CommunityId>),
    roleId: required(d, "role_id", idValue<RoleId>),
    name: required(d, "name", strValue),
    permissions: required(d, "permissions", permissionsValue),
    color: withDefault(d, "color", intValue, 0),
    visible: withDefault(d, "visible", boolValue, false),
    roleType: withDefault(d, "type", intValue, 0),
    mentionable: withDefault(d, "mentionable", boolValue, false),
    position: withDefault(d, "position", intValue, 0),
  };
}

/** A user. Comes from a user profile, the community member list, or a role member list. */
export interface User {
  /** User ID. */
  readonly userId: UserId;
  /** Username. */
  readonly username: string;
  /** Personal nickname. */
  readonly nickname: string;
  /** Avatar. */
  readonly avatar?: string | undefined;
  /**
   * **Account registration time** (Unix seconds), not the time the user joined the community.
   * Join time is {@link User.communityJoinedAt}.
   */
  readonly registeredAt?: number | undefined;
  /** Roles the user holds in the community. */
  readonly roleIds?: readonly RoleId[] | undefined;
  /** Community nickname. */
  readonly communityNickname?: string | undefined;
  /**
   * Time the user joined the community (Unix seconds). Present only when the query includes a
   * community and the user is a member.
   */
  readonly communityJoinedAt?: number | undefined;
  /** Whether this is a bot. */
  readonly isBot?: boolean | undefined;
}

/** @internal */
export function parseUser(raw: unknown): User {
  const d = asObject(raw, "user");
  return {
    userId: required(d, "user_id", idValue<UserId>),
    username: required(d, "username", strValue),
    nickname: required(d, "nickname", strValue),
    avatar: optional(d, "avatar", strValue),
    registeredAt: optional(d, "joined_at", intValue),
    roleIds: optional(d, "role_ids", (v) => asArray(v, "role_ids").map((x) => idValue<RoleId>(x))),
    communityNickname: optional(d, "community_nickname", strValue),
    communityJoinedAt: optional(d, "community_joined_at", intValue),
    isBot: optional(d, "bot", flagValue),
  };
}

/** Invite-code state. A state the SDK does not recognize is kept as the raw string. */
export const InviteCodeState = {
  /** Valid. */
  Valid: "valid",
  /** Expired, or its use count is exhausted. */
  Expired: "expired",
  /**
   * Invalid: it does not exist, was replaced by a refresh, invites are paused, or it is not a
   * code for a community this bot is in.
   */
  Invalid: "invalid",
} as const;
export type InviteCodeState = (typeof InviteCodeState)[keyof typeof InviteCodeState];

/** Result of looking up an invite code. */
export interface InviteCodeStatus {
  /** State. An unrecognized state is kept as the raw string. */
  readonly status: InviteCodeState | (string & {});
  /** The community the invite code belongs to. */
  readonly communityId?: CommunityId | undefined;
  /** The inviter. */
  readonly inviterId?: UserId | undefined;
  /** Expiry time (Unix seconds). `undefined` when it never expires. */
  readonly expiresAt?: number | undefined;
}

/** @internal */
export function parseInviteCodeStatus(raw: unknown): InviteCodeStatus {
  const d = asObject(raw, "invite code status");
  return {
    status: required(d, "status", strValue),
    communityId: optionalId<CommunityId>(d, "community_id"),
    inviterId: optionalId<UserId>(d, "inviter_id"),
    expiresAt: optional(d, "expires_at", intValue),
  };
}

/** A newly created channel. */
export interface CreatedChannel {
  /** ID of the new channel. */
  readonly channelId: ChannelId;
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

/**
 * Common message types.
 *
 * {@link ChannelMessage.messageType} keeps the raw number, so a value not listed here is still a
 * number.
 */
export const MessageType = {
  /** Text message (the default). */
  Text: 0,
  /** Rich-text message. The body is a JSON string. A Markdown message is this type once sent. */
  RichText: 7,
  /** Check-in message. */
  SignIn: 15,
  /** Activity-task card. The body is the card JSON. */
  ActivityTask: 18,
} as const;
export type MessageType = (typeof MessageType)[keyof typeof MessageType];

/** A channel message looked up by ID. Retracted and deleted messages are not returned. */
export interface ChannelMessage {
  /** Message ID. */
  readonly messageId: MessageId;
  /** The channel it is in. */
  readonly channelId: ChannelId;
  /** The sender. */
  readonly authorId: UserId;
  /** Message type. Compare with {@link MessageType}. */
  readonly messageType: number;
  /** The community it is in. `undefined` for a direct message. */
  readonly communityId?: CommunityId | undefined;
  /** The body. A JSON string for a rich-text message. */
  readonly content: string;
  /** Whether it has been edited. */
  readonly isUpdated: boolean;
}

/** @internal */
export function parseChannelMessage(raw: unknown): ChannelMessage {
  const d = asObject(raw, "message");
  return {
    messageId: required(d, "message_id", idValue<MessageId>),
    channelId: required(d, "channel_id", idValue<ChannelId>),
    authorId: required(d, "author_id", idValue<UserId>),
    messageType: required(d, "type", intValue),
    communityId: optionalId<CommunityId>(d, "community_id"),
    content: withDefault(d, "content", strValue, ""),
    isUpdated: withDefault(d, "is_updated", boolValue, false),
  };
}

/** A message that was sent. */
export interface SentMessage {
  /** ID of the new message. */
  readonly messageId: MessageId;
}

/** Result of a batch send. */
export interface BatchSendResult {
  /**
   * Channels that failed to send. Empty means every channel succeeded. The server does not
   * return a per-channel reason.
   */
  readonly failedChannelIds: readonly ChannelId[];
}

/**
 * An attachment on a message or a post.
 *
 * For an image, build it with {@link attachmentFromImageBytes} or
 * {@link Client.attachmentFromUrl}, which fill in the size, MIME type, dimensions, and blur hash.
 */
export interface Attachment {
  /** File name. */
  readonly filename: string;
  /** File URL. */
  readonly url: string;
  /** File size, in bytes. */
  readonly size: number;
  /** MIME type. */
  readonly contentType?: string | undefined;
  /** Width of an image or video. */
  readonly width?: number | undefined;
  /** Height of an image or video. */
  readonly height?: number | undefined;
  /** Thumbnail URL. */
  readonly thumbnail?: string | undefined;
  /** Duration of audio or video, in seconds. */
  readonly durationSecs?: number | undefined;
  /** Blur hash of an image: a blurred preview shown while the image loads. */
  readonly blurHash?: string | undefined;
}

/** @internal */
export function attachmentToJson(a: Attachment): Record<string, unknown> {
  const body: Record<string, unknown> = { filename: a.filename, url: a.url, size: a.size };
  if (a.contentType !== undefined) body.content_type = a.contentType;
  if (a.width !== undefined) body.width = a.width;
  if (a.height !== undefined) body.height = a.height;
  if (a.thumbnail !== undefined) body.thumbnail = a.thumbnail;
  if (a.durationSecs !== undefined) body.duration_secs = a.durationSecs;
  if (a.blurHash !== undefined) body.blur_hash = a.blurHash;
  return body;
}

/** @internal */
export function parseAttachment(raw: unknown): Attachment {
  const d = asObject(raw, "attachment");
  return {
    filename: required(d, "filename", strValue),
    url: required(d, "url", strValue),
    size: required(d, "size", intValue),
    contentType: optional(d, "content_type", strValue),
    width: optional(d, "width", intValue),
    height: optional(d, "height", intValue),
    thumbnail: optional(d, "thumbnail", strValue),
    durationSecs: optional(d, "duration_secs", floatValue),
    blurHash: optional(d, "blur_hash", strValue),
  };
}

// ---------------------------------------------------------------------------
// Images, circles, and posts
// ---------------------------------------------------------------------------

/** An image stored by {@link Client.uploadImage}. */
export interface UploadedImage {
  /** URL of the image at its origin storage. */
  readonly url: string;
  /** CDN URL of the image. Absent when the platform has no CDN configured. */
  readonly cloudfrontUrl?: string | undefined;
  /** Storage path of the image. */
  readonly path: string;
  /** MD5 of the uploaded bytes, in lowercase hex. */
  readonly md5: string;
  /** The URL to put in an attachment: the CDN URL when there is one, otherwise `url`. */
  readonly bestUrl: string;
}

/** @internal */
export function parseUploadedImage(raw: unknown): UploadedImage {
  const d = asObject(raw, "image");
  const url = required(d, "url", strValue);
  const cloudfrontUrl = optional(d, "cloudfront_url", strValue);
  return {
    url,
    cloudfrontUrl,
    path: withDefault(d, "path", strValue, ""),
    md5: withDefault(d, "md5", strValue, ""),
    bestUrl: cloudfrontUrl !== undefined && cloudfrontUrl !== "" ? cloudfrontUrl : url,
  };
}

/** A topic in a circle. */
export interface Topic {
  /** Topic ID. */
  readonly topicId: TopicId;
  /** Name. */
  readonly name: string;
  /** Number of posts filed under the topic. */
  readonly postNumber: number;
  /** Total views of those posts. */
  readonly postPvNumber: number;
  /** Total likes of those posts. */
  readonly postLikeNumber: number;
  /** Sort position within the circle. */
  readonly position: number;
}

/** @internal */
export function parseTopic(raw: unknown): Topic {
  const d = asObject(raw, "topic");
  return {
    topicId: required(d, "topic_id", idValue<TopicId>),
    name: withDefault(d, "name", strValue, ""),
    postNumber: withDefault(d, "post_number", intValue, 0),
    postPvNumber: withDefault(d, "post_pv_number", intValue, 0),
    postLikeNumber: withDefault(d, "post_like_number", intValue, 0),
    position: withDefault(d, "position", intValue, 0),
  };
}

/** A newly published post. */
export interface CreatedPost {
  /** ID of the new post. */
  readonly postId: PostId;
  /** The community the circle belongs to. */
  readonly communityId: CommunityId;
  /** The circle. A circle ID is a channel ID. */
  readonly channelId: ChannelId;
  /** The topic the post was filed under. */
  readonly topicId?: TopicId | undefined;
}

/** @internal */
export function parseCreatedPost(raw: unknown): CreatedPost {
  const d = asObject(raw, "post");
  return {
    postId: required(d, "post_id", idValue<PostId>),
    communityId: required(d, "community_id", idValue<CommunityId>),
    channelId: required(d, "channel_id", idValue<ChannelId>),
    topicId: optionalId<TopicId>(d, "topic_id"),
  };
}

// ---------------------------------------------------------------------------
// User cards
// ---------------------------------------------------------------------------

/** An image on a user card. */
export interface UserCardImage {
  /** URL. */
  readonly url: string;
  /** File name. */
  readonly fileName: string;
  /** MIME type. */
  readonly contentType: string;
  /** Size, in bytes. */
  readonly size: number;
  /** Width. */
  readonly width: number;
  /** Height. */
  readonly height: number;
}

/** An extra information line on a user card. */
export interface UserCardLine {
  /** Upper line. */
  readonly upper: string;
  /** Lower line. */
  readonly lower: string;
}

/** A user card: third-party information shown on a user's profile. At most 5 per user per community. */
export interface UserCard {
  /** First line of the primary information. */
  readonly upper: string;
  /** Second line of the primary information. */
  readonly lower?: string | undefined;
  /** The image on the primary information. */
  readonly image?: UserCardImage | undefined;
  /** Extra information lines. */
  readonly secondary?: readonly UserCardLine[] | undefined;
}

/** @internal */
export function userCardToJson(card: UserCard): Record<string, unknown> {
  const primary: Record<string, unknown> = { upper: card.upper };
  if (card.lower !== undefined) primary.lower = card.lower;
  if (card.image !== undefined) {
    const i = card.image;
    primary.image = {
      file_name: i.fileName,
      size: i.size,
      url: i.url,
      width: i.width,
      height: i.height,
      content_type: i.contentType,
    };
  }
  return {
    primary,
    secondary: (card.secondary ?? []).map((line) => ({ upper: line.upper, lower: line.lower })),
  };
}

// ---------------------------------------------------------------------------
// Slash commands
// ---------------------------------------------------------------------------

/** How a command interacts. */
export const CommandType = {
  /** Open a mini program. */
  MiniProgram: 0,
  /** Open an H5 page. */
  H5: 1,
  /**
   * An application command: when a user runs it, the bot receives an `interactionCreate` event
   * on the push connection.
   */
  ApplicationCommand: 3,
} as const;
export type CommandType = (typeof CommandType)[keyof typeof CommandType];

/** Who can see the command. */
export const VisibleLevel = {
  /** Visible to everyone (the default). */
  All: 0,
  /** Visible in direct messages. */
  DirectMessage: 1,
  /** Visible to community managers. */
  CommunityManager: 2,
  /** Visible in the community. */
  Community: 3,
} as const;
export type VisibleLevel = (typeof VisibleLevel)[keyof typeof VisibleLevel];

/** Where the command is displayed. */
export const DisplayMode = {
  /** Shown in the command list (the default). */
  Normal: 0,
  /** Shown on the app's public profile page. */
  Commonly: 1,
} as const;
export type DisplayMode = (typeof DisplayMode)[keyof typeof DisplayMode];

/** The value type of a command option. */
export const CommandOptionType = {
  /** A string. */
  String: 3,
  /** An integer. */
  Integer: 4,
  /** A boolean. */
  Boolean: 5,
} as const;
export type CommandOptionType = (typeof CommandOptionType)[keyof typeof CommandOptionType];

/** A preset value for a command option. */
export interface CommandChoice {
  /** Display name. */
  readonly name: string;
  /** The value. Its type must match the option type. */
  readonly value: string | number | bigint | boolean;
}

/** A command option. */
export interface CommandOption {
  /** Option name. */
  readonly name: string;
  /** Value type. */
  readonly optionType: CommandOptionType;
  /** Description. */
  readonly description?: string | undefined;
  /** Whether it is required. Defaults to `false`. */
  readonly required?: boolean | undefined;
  /** Preset values. Each value's type must match {@link CommandOption.optionType}. */
  readonly choices?: readonly CommandChoice[] | undefined;
}

/**
 * A slash-command definition, used to install and update commands.
 *
 * ```ts
 * const roll: Command = {
 *   name: "roll",
 *   commandType: CommandType.ApplicationCommand,
 *   description: "Roll a die",
 *   options: [{ name: "sides", optionType: CommandOptionType.Integer, required: true }],
 * };
 * ```
 */
export interface Command {
  /** Command name. Must be unique within one bot. */
  readonly name: string;
  /** How the command interacts. */
  readonly commandType: CommandType;
  /** Description. */
  readonly description?: string | undefined;
  /**
   * ID of an existing command. Including it when installing keeps that command; omitting it
   * creates a new one.
   */
  readonly commandId?: IdLike | undefined;
  /** Who can see it. Defaults to {@link VisibleLevel.All}. */
  readonly visibleLevel?: VisibleLevel | undefined;
  /** Where it is displayed. */
  readonly displayMode?: DisplayMode | undefined;
  /** Pin timestamp (Unix seconds), used for sorting. */
  readonly pin?: number | undefined;
  /**
   * Command content, for example the URL of a mini program or an H5 page. The shape depends on
   * the command type.
   */
  readonly content?: unknown;
  /** Options. Only {@link CommandType.ApplicationCommand} may have options. */
  readonly options?: readonly CommandOption[] | undefined;
}

function choiceMatches(choice: CommandChoice, optionType: CommandOptionType): boolean {
  switch (typeof choice.value) {
    case "boolean":
      return optionType === CommandOptionType.Boolean;
    case "bigint":
      return optionType === CommandOptionType.Integer;
    case "number":
      return Number.isInteger(choice.value) && optionType === CommandOptionType.Integer;
    case "string":
      return optionType === CommandOptionType.String;
    default:
      return false;
  }
}

/** Local validation, using the same rules as the server. Returns the problem, if any. */
export function validateCommand(command: Command): string | undefined {
  if (typeof command.name !== "string" || command.name.trim() === "") {
    return "command name must not be empty";
  }
  const options = command.options ?? [];
  if (options.length > 0 && command.commandType !== CommandType.ApplicationCommand) {
    return `command \`${command.name}\`: only ApplicationCommand commands may have options`;
  }
  for (const option of options) {
    for (const choice of option.choices ?? []) {
      if (!choiceMatches(choice, option.optionType)) {
        return (
          `command \`${command.name}\` option \`${option.name}\`: ` +
          `choice \`${choice.name}\` does not match the option type`
        );
      }
    }
  }
  return undefined;
}

/** @internal */
export function commandToJson(command: Command, commandId?: string): Record<string, unknown> {
  const body: Record<string, unknown> = {
    name: command.name,
    description: command.description ?? null,
    visible_level: command.visibleLevel ?? VisibleLevel.All,
    type: command.commandType,
  };
  if (commandId !== undefined) body.command_id = commandId;
  if (command.displayMode !== undefined) body.display_mode = command.displayMode;
  if (command.pin !== undefined) body.pin = command.pin;
  if (command.content !== undefined && command.content !== null) body.content = command.content;
  const options = command.options ?? [];
  if (options.length > 0) {
    body.options = options.map((option) => {
      const o: Record<string, unknown> = {
        name: option.name,
        description: option.description ?? null,
        type: option.optionType,
        required: option.required ?? false,
      };
      const choices = option.choices ?? [];
      if (choices.length > 0) o.choices = choices.map((c) => ({ name: c.name, value: c.value }));
      return o;
    });
  }
  return body;
}
