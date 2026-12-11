/**
 * Distinct types for each kind of ID.
 *
 * Platform IDs are unsigned 64-bit snowflakes, which exceed JavaScript's safe integer range, so
 * the SDK always hands them to you as decimal strings. Each kind has its own branded type, so a
 * type checker flags a channel ID used where a message ID belongs.
 *
 * Methods accept any {@link IdLike}: a string of digits, a `bigint`, or a `number` within the
 * safe integer range.
 *
 * @module
 */

declare const brand: unique symbol;

/** A string tagged with the kind of ID it holds. At runtime it is a plain string. */
export type Branded<Kind extends string> = string & { readonly [brand]: Kind };

/** Bot ID. Same as the application ID. */
export type BotId = Branded<"BotId">;
/** Community ID. */
export type CommunityId = Branded<"CommunityId">;
/** Channel ID. A category is also a channel, so a category ID uses this type too. */
export type ChannelId = Branded<"ChannelId">;
/** Message ID. */
export type MessageId = Branded<"MessageId">;
/** User ID. */
export type UserId = Branded<"UserId">;
/** Role ID. */
export type RoleId = Branded<"RoleId">;
/** Slash command ID. */
export type CommandId = Branded<"CommandId">;
/** Post ID. */
export type PostId = Branded<"PostId">;
/** Topic ID. */
export type TopicId = Branded<"TopicId">;

/**
 * What a method accepts as an ID: a string of digits, a `bigint`, or a safe-integer `number`.
 *
 * Every ID the SDK returns is a string, so it can be passed straight back.
 */
export type IdLike = string | bigint | number;
