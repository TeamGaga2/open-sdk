// A bot that replies automatically when it receives a message.
//
//	TGG_BOT_TOKEN=xxx go run ./examples/echo_bot
package main

import (
	"context"
	"errors"
	"fmt"
	"io"
	"log"

	"git.teamgaga.com/teamgaga/server/teamgaga-bot/go"
)

func main() {
	ctx := context.Background()
	client, err := teamgaga.NewClientFromEnv()
	if err != nil {
		log.Fatal(err)
	}
	me, err := client.GetMe(ctx)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Printf("logged in as %s (%s)\n", me.Name, me.BotID)

	stream, err := client.Push(ctx, teamgaga.PushOptions{Filter: teamgaga.PushFilterMessages})
	if err != nil {
		log.Fatal(err)
	}
	defer stream.Close()

	for {
		event, err := stream.Next(ctx)
		if errors.Is(err, io.EOF) {
			return
		}
		if err != nil {
			log.Fatal(err)
		}
		switch message := event.(type) {
		case teamgaga.MessageEvent:
			// Do not reply to messages from this bot (or any other bot), or the
			// replies loop forever.
			if message.Author != nil && message.Author.IsBot != nil && *message.Author.IsBot {
				continue
			}
			if message.UserID == teamgaga.UserID(me.BotID) {
				continue
			}
			if message.Content == nil || *message.Content == "" {
				continue
			}
			go reply(ctx, client, message)
		case teamgaga.ReconnectingEvent:
			fmt.Printf("connection lost (%s), reconnect #%d in %s\n", message.Reason, message.Attempt, message.Delay)
		case teamgaga.ReconnectedEvent:
			fmt.Println("reconnected")
		}
	}
}

func reply(ctx context.Context, client teamgaga.Client, message teamgaga.MessageEvent) {
	content := "echo: " + *message.Content
	_, err := client.SendMessage(ctx, teamgaga.SendMessageParams{
		ChannelID: message.ChannelID,
		Content:   content,
		QuoteID:   new(message.MessageID),
	})
	if err != nil {
		log.Printf("reply failed: %v", err)
	}
}
