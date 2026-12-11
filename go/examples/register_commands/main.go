// Register slash commands and handle the events fired when a user runs one.
//
//	TGG_BOT_TOKEN=xxx go run ./examples/register_commands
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
	// Command API paths include the application ID, which is the bot ID.
	me, err := client.GetMe(ctx)
	if err != nil {
		log.Fatal(err)
	}

	option := teamgaga.NewCommandOption("sides", teamgaga.CommandOptionTypeInteger)
	option.Description = new("Number of sides")
	option.Choices = []teamgaga.CommandChoice{
		teamgaga.NewCommandChoice("Six-sided", 6),
		teamgaga.NewCommandChoice("Twenty-sided", 20),
	}
	command := teamgaga.NewCommand("roll", teamgaga.CommandTypeApplicationCommand)
	command.Description = new("Roll a die")
	command.Options = []teamgaga.CommandOption{option}

	// Full replace: these commands become the bot's entire command set.
	if err := client.InstallCommands(ctx, teamgaga.InstallCommandsParams{
		BotID:    me.BotID,
		Commands: []teamgaga.Command{command},
	}); err != nil {
		log.Fatal(err)
	}
	fmt.Println("commands installed")

	stream, err := client.Push(ctx, teamgaga.PushOptions{Filter: teamgaga.PushFilterEvents})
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
		if interaction, ok := event.(teamgaga.InteractionCreateEvent); ok {
			// The shape of Data depends on the command. This example only prints it.
			fmt.Printf("user %v in channel %v ran a command: %s\n",
				interaction.UserID, interaction.ChannelID, interaction.Data)
		}
	}
}
