// Send a Markdown message.
//
//	TGG_BOT_TOKEN=xxx go run ./examples/send_markdown <channel_id>
package main

import (
	"context"
	"fmt"
	"log"
	"os"
	"strconv"

	"git.teamgaga.com/teamgaga/server/teamgaga-bot/go"
)

func main() {
	if len(os.Args) != 2 {
		log.Fatal("usage: send_markdown <channel_id>")
	}
	channelID, err := strconv.ParseUint(os.Args[1], 10, 64)
	if err != nil {
		log.Fatalf("channel_id: %v", err)
	}

	client, err := teamgaga.NewClientFromEnv()
	if err != nil {
		log.Fatal(err)
	}

	// The dialect matches Discord: bold is only **text**, __text__ is underline,
	// and a single newline is a line break.
	const content = `## This week's event
**Signup deadline**: Friday 20:00
- Check in for points
- Invite a friend for an extra +50
> Details: <#123456>`

	sent, err := client.SendMarkdownMessage(context.Background(), teamgaga.SendMarkdownMessageParams{
		ChannelID: teamgaga.ChannelID(channelID),
		Title:     new("Event notice"),
		Content:   content,
	})
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println("sent message", sent.MessageID)
}
