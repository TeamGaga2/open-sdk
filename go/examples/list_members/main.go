// Page through community members. The SDK fetches one page at a time; you
// control paging.
//
//	TGG_BOT_TOKEN=xxx go run ./examples/list_members <community_id> [role_id]
package main

import (
	"context"
	"fmt"
	"log"
	"os"
	"strconv"

	"git.teamgaga.com/teamgaga/server/teamgaga-bot/go"
)

const pageSize uint32 = 50

func main() {
	if len(os.Args) < 2 || len(os.Args) > 3 {
		log.Fatal("usage: list_members <community_id> [role_id]")
	}
	communityID, err := strconv.ParseUint(os.Args[1], 10, 64)
	if err != nil {
		log.Fatalf("community_id: %v", err)
	}
	var roleID *uint64
	if len(os.Args) == 3 {
		value, err := strconv.ParseUint(os.Args[2], 10, 64)
		if err != nil {
			log.Fatalf("role_id: %v", err)
		}
		roleID = &value
	}

	ctx := context.Background()
	client, err := teamgaga.NewClientFromEnv()
	if err != nil {
		log.Fatal(err)
	}

	if roleID == nil {
		listCommunityMembers(ctx, client, teamgaga.CommunityID(communityID))
	} else {
		listRoleMembers(ctx, client, teamgaga.CommunityID(communityID), teamgaga.RoleID(*roleID))
	}
}

func listCommunityMembers(ctx context.Context, client teamgaga.Client, communityID teamgaga.CommunityID) {
	// Community members page by number, starting at 1. A page shorter than the
	// page size is the last page. Order is unstable, so members who join or
	// leave while you page can be repeated or skipped.
	page := uint32(1)
	for {
		members, err := client.ListMembers(ctx, teamgaga.ListMembersParams{
			CommunityID: communityID,
			Page:        new(page),
			Limit:       new(pageSize),
		})
		if err != nil {
			log.Fatal(err)
		}
		printMembers(members)
		if len(members) < int(pageSize) {
			return
		}
		page++
	}
}

func listRoleMembers(ctx context.Context, client teamgaga.Client, communityID teamgaga.CommunityID, roleID teamgaga.RoleID) {
	// Role members page by cursor: pass the last member ID of the previous page.
	// Stop only on an empty page; a short page does not mean you are done.
	var after *teamgaga.UserID
	for {
		params := teamgaga.ListRoleMembersParams{
			CommunityID: communityID,
			RoleID:      roleID,
			Limit:       new(pageSize),
			After:       after,
		}
		members, err := client.ListRoleMembers(ctx, params)
		if err != nil {
			log.Fatal(err)
		}
		if len(members) == 0 {
			return
		}
		printMembers(members)
		last := members[len(members)-1].UserID
		after = &last
	}
}

func printMembers(members []teamgaga.User) {
	for _, member := range members {
		fmt.Printf("%s\t%s\n", member.UserID, member.Nickname)
	}
}
