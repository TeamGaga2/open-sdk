package teamgaga

import (
	"os"
	"reflect"
	"strings"
	"testing"
)

type readmeOutline struct {
	headingLevels []int
	codeBlocks    []string
	tableRows     []int
}

func outlineMarkdown(markdown string) readmeOutline {
	outline := readmeOutline{}
	inCode := false
	currentTable := 0
	for _, line := range strings.Split(markdown, "\n") {
		if rest, ok := strings.CutPrefix(line, "```"); ok {
			if !inCode {
				outline.codeBlocks = append(outline.codeBlocks, strings.TrimSpace(rest))
			}
			inCode = !inCode
			continue
		}
		if inCode {
			continue
		}
		if strings.HasPrefix(line, "|") {
			currentTable++
			continue
		}
		if currentTable > 0 {
			outline.tableRows = append(outline.tableRows, currentTable)
			currentTable = 0
		}
		level := 0
		for level < len(line) && line[level] == '#' {
			level++
		}
		if level > 0 && level < len(line) && line[level] == ' ' {
			outline.headingLevels = append(outline.headingLevels, level)
		}
	}
	if currentTable > 0 {
		outline.tableRows = append(outline.tableRows, currentTable)
	}
	return outline
}

func TestReadmeTranslationsHaveTheSameStructure(t *testing.T) {
	en, err := os.ReadFile("README.md")
	if err != nil {
		t.Fatalf("read README.md: %v", err)
	}
	zh, err := os.ReadFile("README.zh-CN.md")
	if err != nil {
		t.Fatalf("read README.zh-CN.md: %v", err)
	}
	enOutline := outlineMarkdown(string(en))
	zhOutline := outlineMarkdown(string(zh))
	if !reflect.DeepEqual(enOutline, zhOutline) {
		t.Fatalf("README.md and README.zh-CN.md have drifted apart; update both together\nEN: %#v\nZH: %#v", enOutline, zhOutline)
	}
}

func TestOutlineDetectsDrift(t *testing.T) {
	base := "# T\n\n## A\n\n```go\nx\n```\n\n| a |\n|---|\n| 1 |\n"
	extraRow := base + "| 2 |\n"
	extraHeading := "# T\n\n## A\n\n### B\n\n```go\nx\n```\n\n| a |\n|---|\n| 1 |\n"
	if reflect.DeepEqual(outlineMarkdown(base), outlineMarkdown(extraRow)) {
		t.Error("outline did not detect an extra table row")
	}
	if reflect.DeepEqual(outlineMarkdown(base), outlineMarkdown(extraHeading)) {
		t.Error("outline did not detect an extra heading")
	}
	if !reflect.DeepEqual(outlineMarkdown(base), outlineMarkdown(base)) {
		t.Error("outline is not deterministic")
	}
}
