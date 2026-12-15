// Call every API against a real environment. Parameters are in
// smoke.env.example. Run it with scripts/smoke.sh go.
//
// Each step prints PASS / FAIL / SKIP, then a summary. The process exits with 1
// when any step fails. A "reachable" step only checks routing, auth, and
// parsing: success or that API's own service error both pass. Shared errors
// (auth, rate limit, network, decode failure) fail the step.
package main

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"image"
	"image/color"
	"image/png"
	"io"
	"os"
	"strconv"
	"time"

	"git.teamgaga.com/teamgaga/server/teamgaga-bot/go"
)

type report struct {
	pass    int
	fail    int
	skipped int
}

func (r *report) ok(name string, err error) bool {
	if err != nil {
		r.fail++
		fmt.Printf("FAIL %s: %v\n", name, err)
		return false
	}
	r.pass++
	fmt.Printf("PASS %s\n", name)
	return true
}

func (r *report) okValue(name, detail string, err error) bool {
	if err != nil {
		r.fail++
		fmt.Printf("FAIL %s: %v\n", name, err)
		return false
	}
	r.pass++
	fmt.Printf("PASS %s: %s\n", name, detail)
	return true
}

// reachable accepts either success or this API's own service error.
func (r *report) reachable(name string, err error) {
	if err == nil {
		r.pass++
		fmt.Printf("PASS %s\n", name)
		return
	}
	if _, ok := errors.AsType[*teamgaga.ServiceError](err); ok {
		r.pass++
		fmt.Printf("PASS %s: service error (API is reachable): %v\n", name, err)
		return
	}
	r.fail++
	fmt.Printf("FAIL %s: %v\n", name, err)
}

func (r *report) skip(name, why string) {
	r.skipped++
	fmt.Printf("SKIP %s: %s\n", name, why)
}

func envID(name string) *uint64 {
	raw := os.Getenv(name)
	if raw == "" {
		return nil
	}
	value, err := strconv.ParseUint(raw, 10, 64)
	if err != nil {
		fmt.Fprintf(os.Stderr, "%s=%s is not a number; treating it as unset\n", name, raw)
		return nil
	}
	return &value
}

func envFlag(name string) bool { return os.Getenv(name) == "1" }

type pushOutcome struct {
	events []teamgaga.PushEvent
	err    error
}

func main() {
	client, err := teamgaga.NewClientFromEnv()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	ctx := context.Background()
	community := envID("TGG_COMMUNITY_ID")
	channel := envID("TGG_CHANNEL_ID")
	user := envID("TGG_USER_ID")
	role := envID("TGG_ROLE_ID")
	cardMessage := envID("TGG_CARD_MESSAGE_ID")
	circle := envID("TGG_CIRCLE_ID")
	pushWait := uint64(60)
	if value := envID("TGG_SMOKE_PUSH_WAIT"); value != nil {
		pushWait = *value
	}
	var r report

	// ---- Bot ----
	me, err := client.GetMe(ctx)
	if !r.okValue("get_me", short(me), err) {
		fmt.Println("\nget_me failed. The token or the service URL is wrong. Later steps will not run.")
		os.Exit(1)
	}

	// ---- Push: connect first so messages and events from later steps can be received ----
	var pushEvents chan pushOutcome
	if stream, err := client.Push(ctx, teamgaga.PushOptions{Filter: teamgaga.PushFilterAll}); err != nil {
		r.fail++
		fmt.Printf("FAIL push.connect: %v\n", err)
	} else {
		r.pass++
		fmt.Printf("PASS push.connect: connected, collecting events for the next %d seconds\n", pushWait)
		fmt.Println("     (you can send a message by hand in the test channel to confirm it arrives)")
		pushEvents = make(chan pushOutcome, 1)
		go collectPush(stream, time.Duration(pushWait)*time.Second, pushEvents)
		defer stream.Close()
	}

	// ---- Community ----
	if community != nil {
		communityID := teamgaga.CommunityID(*community)
		params := teamgaga.GetCommunityParams{CommunityID: communityID}
		value, err := client.GetCommunity(ctx, params)
		r.okValue("get_community", short(value), err)
		count, err := client.GetMemberCount(ctx, teamgaga.GetMemberCountParams{CommunityID: communityID})
		r.okValue("get_member_count", strconv.FormatUint(count, 10), err)
		owner, err := client.GetCommunityOwner(ctx, teamgaga.GetCommunityOwnerParams{CommunityID: communityID})
		r.okValue("get_community_owner", owner.String(), err)
		members, err := client.ListMembers(ctx, teamgaga.ListMembersParams{
			CommunityID: communityID,
			Page:        new(uint32(1)),
			Limit:       new(uint32(5)),
		})
		r.okValue("list_members", fmt.Sprintf("%d members", len(members)), err)
		roles, err := client.ListRoles(ctx, teamgaga.ListRolesParams{CommunityID: communityID})
		r.okValue("list_roles", fmt.Sprintf("%d roles", len(roles)), err)
		channels, err := client.ListChannels(ctx, teamgaga.ListChannelsParams{CommunityID: communityID})
		r.okValue("list_channels", fmt.Sprintf("%d channels", len(channels)), err)
		if role != nil {
			members, err := client.ListRoleMembers(ctx, teamgaga.ListRoleMembersParams{
				CommunityID: communityID,
				RoleID:      teamgaga.RoleID(*role),
				Limit:       new(uint32(5)),
			})
			r.okValue("list_role_members", fmt.Sprintf("%d members", len(members)), err)
		} else {
			r.skip("list_role_members", "TGG_ROLE_ID is unset")
		}
	} else {
		for _, name := range []string{"get_community", "get_member_count", "get_community_owner", "list_members", "list_roles", "list_channels", "list_role_members"} {
			r.skip(name, "TGG_COMMUNITY_ID is unset")
		}
	}

	code := os.Getenv("TGG_INVITE_CODE")
	if code == "" {
		code = "sdksmoke0"
	}
	invite, err := client.GetInviteCodeStatus(ctx, teamgaga.GetInviteCodeStatusParams{Code: code})
	if err == nil {
		r.pass++
		fmt.Printf("PASS get_invite_code_status: %v\n", invite.Status)
	} else {
		r.reachable("get_invite_code_status", err)
	}

	// ---- Messages ----
	if channel != nil {
		channelID := teamgaga.ChannelID(*channel)
		sent, err := client.SendMessage(ctx, teamgaga.SendMessageParams{
			ChannelID:          channelID,
			Content:            "SDK smoke test: text message (retracted shortly)",
			AllowUserReactions: new(true),
		})
		if r.okValue("send_message", sent.MessageID.String(), err) {
			messageID := sent.MessageID
			message, err := client.GetMessage(ctx, teamgaga.GetMessageParams{ChannelID: channelID, MessageID: messageID})
			r.okValue("get_message", short(message), err)
			r.ok("edit_message", client.EditMessage(ctx, teamgaga.EditMessageParams{
				ChannelID: channelID,
				MessageID: messageID,
				Content:   "SDK smoke test: text message (edited, retracted shortly)",
			}))
			if user != nil {
				slotMessage := messageID
				if cardMessage != nil {
					slotMessage = teamgaga.MessageID(*cardMessage)
				}
				r.ok("set_message_slots", client.SetMessageSlots(ctx, teamgaga.SetMessageSlotsParams{
					ChannelID: channelID,
					MessageID: slotMessage,
					MemberID:  teamgaga.UserID(*user),
					Slots:     []string{"x_1"},
				}))
			} else {
				r.skip("set_message_slots", "TGG_USER_ID is unset")
			}
			r.ok("set_reaction", client.SetReaction(ctx, teamgaga.SetReactionParams{
				ChannelID: channelID,
				MessageID: messageID,
				Name:      "👍",
			}))
			r.ok("retract_message", client.RetractMessage(ctx, teamgaga.RetractMessageParams{
				ChannelID: channelID,
				MessageID: messageID,
			}))
		} else {
			for _, name := range []string{"get_message", "edit_message", "set_reaction", "set_message_slots", "retract_message"} {
				r.skip(name, "send_message failed")
			}
		}

		markdown, err := client.SendMarkdownMessage(ctx, teamgaga.SendMarkdownMessageParams{
			ChannelID: channelID,
			Title:     new("SDK smoke test"),
			Content:   "**Markdown** message (retracted shortly)",
		})
		if r.okValue("send_markdown_message", markdown.MessageID.String(), err) {
			r.ok("retract_message(markdown)", client.RetractMessage(ctx, teamgaga.RetractMessageParams{
				ChannelID: channelID,
				MessageID: markdown.MessageID,
			}))
		}

		batch, err := client.BatchSendMessage(ctx, teamgaga.BatchSendMessageParams{
			ChannelIDs: []teamgaga.ChannelID{channelID},
			Content:    "SDK smoke test: batch send (this API returns no message ID; delete it by hand)",
		})
		switch {
		case err != nil:
			r.fail++
			fmt.Printf("FAIL batch_send_message: %v\n", err)
		case len(batch.FailedChannelIDs) > 0:
			r.fail++
			fmt.Printf("FAIL batch_send_message: channel send failed %v\n", batch.FailedChannelIDs)
		default:
			r.pass++
			fmt.Println("PASS batch_send_message")
		}
	} else {
		for _, name := range []string{"send_message", "get_message", "edit_message", "set_reaction", "set_message_slots", "retract_message", "send_markdown_message", "batch_send_message"} {
			r.skip(name, "TGG_CHANNEL_ID is unset")
		}
	}

	// ---- Users and member management ----
	if community != nil && user != nil {
		communityID := teamgaga.CommunityID(*community)
		userID := teamgaga.UserID(*user)
		communityParam := teamgaga.CommunityID(communityID)
		value, err := client.GetUser(ctx, teamgaga.GetUserParams{UserID: userID, CommunityID: &communityParam})
		r.okValue("get_user", short(value), err)

		mute := teamgaga.MuteMemberParams{
			CommunityID: communityID,
			UserID:      userID,
			Duration:    60 * time.Second,
		}
		if channel != nil {
			mute.ChannelID = new(teamgaga.ChannelID(*channel))
		}
		r.ok("mute_member", client.MuteMember(ctx, mute))
		r.ok("unmute_member", client.UnmuteMember(ctx, teamgaga.UnmuteMemberParams{
			CommunityID: communityID,
			UserID:      userID,
		}))
		r.reachable("unban_member", client.UnbanMember(ctx, teamgaga.UnbanMemberParams{
			CommunityID: communityID,
			UserID:      userID,
		}))
		if role != nil {
			r.ok("update_member_roles(add)", client.UpdateMemberRoles(ctx, teamgaga.UpdateMemberRolesParams{
				CommunityID: communityID,
				MemberID:    userID,
				AddRoleIDs:  []teamgaga.RoleID{teamgaga.RoleID(*role)},
			}))
			r.ok("update_member_roles(remove)", client.UpdateMemberRoles(ctx, teamgaga.UpdateMemberRolesParams{
				CommunityID:   communityID,
				MemberID:      userID,
				RemoveRoleIDs: []teamgaga.RoleID{teamgaga.RoleID(*role)},
			}))
		} else {
			r.skip("update_member_roles", "TGG_ROLE_ID is unset")
		}

		card := teamgaga.NewUserCard("SDK smoke test")
		card.Lower = new("deleted shortly")
		r.ok("set_user_card", client.SetUserCard(ctx, teamgaga.SetUserCardParams{
			UserID:      userID,
			CommunityID: communityID,
			Card:        card,
		}))
		r.ok("delete_user_card", client.DeleteUserCard(ctx, teamgaga.DeleteUserCardParams{
			UserID:      userID,
			CommunityID: communityID,
		}))
	} else {
		for _, name := range []string{"get_user", "mute_member", "unmute_member", "unban_member", "update_member_roles", "set_user_card", "delete_user_card"} {
			r.skip(name, "TGG_COMMUNITY_ID or TGG_USER_ID is unset")
		}
	}

	// ---- Link channel (leaves a trace) ----
	if community != nil && envFlag("TGG_SMOKE_CREATE_CHANNEL") {
		created, err := client.CreateLinkChannel(ctx, teamgaga.CreateLinkChannelParams{
			CommunityID: teamgaga.CommunityID(*community),
			Name:        "sdk-smoke",
			Link:        "https://example.com",
		})
		if r.okValue("create_link_channel", created.ChannelID.String(), err) {
			r.ok("update_link_channel", client.UpdateLinkChannel(ctx, teamgaga.UpdateLinkChannelParams{
				CommunityID: teamgaga.CommunityID(*community),
				ChannelID:   created.ChannelID,
				Link:        "https://example.com/updated",
			}))
			fmt.Printf("     delete the link channel sdk-smoke (%s) by hand\n", created.ChannelID)
		}
	} else {
		r.skip("create_link_channel", "TGG_SMOKE_CREATE_CHANNEL is not 1")
		r.skip("update_link_channel", "TGG_SMOKE_CREATE_CHANNEL is not 1")
	}

	// ---- Circles ----
	if circle != nil {
		circleID := teamgaga.ChannelID(*circle)
		topics, err := client.ListTopics(ctx, teamgaga.ListTopicsParams{CircleID: circleID})
		r.okValue("list_topics", fmt.Sprintf("%d topics", len(topics)), err)
		if envFlag("TGG_SMOKE_CIRCLE") {
			imageBytes := smokeImage()
			uploaded, err := client.UploadImage(ctx, teamgaga.UploadImageParams{Image: imageBytes})
			if r.okValue("upload_image", uploaded.BestURL(), err) {
				picture, err := teamgaga.NewAttachmentFromImageBytes(uploaded.BestURL(), imageBytes)
				if err != nil {
					r.fail++
					fmt.Printf("FAIL create_post: building the attachment failed: %v\n", err)
				} else {
					post, err := client.CreatePost(ctx, teamgaga.CreatePostParams{
						CircleID:    circleID,
						Title:       "sdk-smoke",
						Content:     "teamgaga-bot smoke post",
						Cover:       picture,
						Attachments: []teamgaga.Attachment{picture},
					})
					if r.okValue("create_post", post.PostID.String(), err) {
						fmt.Printf("     there is no delete API for posts; delete post %s by hand\n", post.PostID)
					}
				}
			} else {
				r.skip("create_post", "upload_image failed")
			}
		} else {
			r.skip("upload_image", "TGG_SMOKE_CIRCLE is not 1")
			r.skip("create_post", "TGG_SMOKE_CIRCLE is not 1")
		}
	} else {
		for _, name := range []string{"list_topics", "upload_image", "create_post"} {
			r.skip(name, "TGG_CIRCLE_ID is unset")
		}
	}

	// ---- Slash commands ----
	if envFlag("TGG_SMOKE_COMMANDS") {
		command := teamgaga.NewCommand("sdk_smoke", teamgaga.CommandTypeApplicationCommand)
		command.Description = new("SDK smoke test")
		r.ok("install_commands", client.InstallCommands(ctx, teamgaga.InstallCommandsParams{
			BotID:    me.BotID,
			Commands: []teamgaga.Command{command},
		}))
	} else {
		r.skip("install_commands", "TGG_SMOKE_COMMANDS is not 1 (full replace; it wipes existing commands)")
	}

	if commandID := envID("TGG_COMMAND_ID"); commandID != nil {
		r.skip("update_command / delete_command", "a real TGG_COMMAND_ID is set; skipped so it is not deleted by mistake")
	} else {
		command := teamgaga.NewCommand("sdk_smoke", teamgaga.CommandTypeApplicationCommand)
		command.Description = new("x")
		r.reachable("update_command", client.UpdateCommand(ctx, teamgaga.UpdateCommandParams{
			BotID:     me.BotID,
			CommandID: 1,
			Command:   command,
		}))
		r.reachable("delete_command", client.DeleteCommand(ctx, teamgaga.DeleteCommandParams{
			BotID:     me.BotID,
			CommandID: 1,
		}))
	}

	// ---- Push result ----
	if pushEvents != nil {
		fmt.Printf("\nwaiting for push collection to finish (up to %d seconds)...\n", pushWait)
		outcome := <-pushEvents
		if outcome.err != nil {
			r.fail++
			fmt.Printf("FAIL push.stream: %v\n", outcome.err)
		} else {
			r.pass++
			messages := 0
			for _, event := range outcome.events {
				if _, ok := event.(teamgaga.MessageEvent); ok {
					messages++
				}
			}
			fmt.Printf("PASS push.stream: the connection stayed up and received %d events (%d messages)\n", len(outcome.events), messages)
			if len(outcome.events) == 0 {
				fmt.Println("     no events arrived. If you posted in the channel, check that push is enabled and the bot is in that channel")
			}
		}
	}

	fmt.Printf("\nsummary: PASS %d  FAIL %d  SKIP %d\n", r.pass, r.fail, r.skipped)
	if r.fail > 0 {
		os.Exit(1)
	}
}

func collectPush(stream teamgaga.PushStream, wait time.Duration, done chan<- pushOutcome) {
	ctx, cancel := context.WithTimeout(context.Background(), wait)
	defer cancel()
	var events []teamgaga.PushEvent
	for {
		event, err := stream.Next(ctx)
		switch {
		case err == nil:
			fmt.Printf("     push received: %s\n", short(event))
			events = append(events, event)
		case errors.Is(err, context.DeadlineExceeded):
			done <- pushOutcome{events: events}
			return
		case errors.Is(err, io.EOF):
			done <- pushOutcome{events: events, err: errors.New("push stream ended unexpectedly")}
			return
		default:
			done <- pushOutcome{events: events, err: err}
			return
		}
	}
}

func smokeImage() []byte {
	img := image.NewNRGBA(image.Rect(0, 0, 64, 64))
	for y := range 64 {
		for x := range 64 {
			img.SetNRGBA(x, y, color.NRGBA{R: uint8(x * 4), G: uint8(y * 4), B: 160, A: 255})
		}
	}
	var buf bytes.Buffer
	if err := png.Encode(&buf, img); err != nil {
		panic(err)
	}
	return buf.Bytes()
}

func short(value any) string {
	text := fmt.Sprintf("%v", value)
	if len(text) > 160 {
		return text[:160] + "…"
	}
	return text
}
