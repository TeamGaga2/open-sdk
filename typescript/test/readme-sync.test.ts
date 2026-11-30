/**
 * Keeps each README.md / README.zh-CN.md pair structurally in sync.
 *
 * The two files are translations of each other. This test cannot judge the translation, but it
 * catches a section, code block, or table row that was added to one file and forgotten in the
 * other. It covers the TypeScript SDK's READMEs; the Rust and Python suites cover their own and
 * the repository root's.
 */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

interface Outline {
  /** Heading levels in document order, e.g. `[1, 2, 2, 3]`. */
  headingLevels: number[];
  /** Language tag of each fenced code block, in order. */
  codeBlocks: string[];
  /** Number of rows in each table, in order. */
  tableRows: number[];
}

function outline(markdown: string): Outline {
  const result: Outline = { headingLevels: [], codeBlocks: [], tableRows: [] };
  let inCode = false;
  let currentTable = 0;
  for (const line of markdown.split("\n")) {
    if (line.startsWith("```")) {
      if (!inCode) result.codeBlocks.push(line.slice(3).trim());
      inCode = !inCode;
      continue;
    }
    if (inCode) continue;
    if (line.startsWith("|")) {
      currentTable++;
      continue;
    }
    if (currentTable) {
      result.tableRows.push(currentTable);
      currentTable = 0;
    }
    const level = /^#+/.exec(line)?.[0].length ?? 0;
    if (level && line.slice(level).startsWith(" ")) result.headingLevels.push(level);
  }
  if (currentTable) result.tableRows.push(currentTable);
  return result;
}

const read = (name: string) => readFileSync(new URL(`../${name}`, import.meta.url), "utf8");

describe("README translations", () => {
  it("have the same structure", () => {
    expect(
      outline(read("README.zh-CN.md")),
      "README.md and README.zh-CN.md have drifted apart; update both together",
    ).toEqual(outline(read("README.md")));
  });

  it("detects drift", () => {
    const base = "# T\n\n## A\n\n```ts\nx\n```\n\n| a |\n|---|\n| 1 |\n";
    const extraRow = `${base}| 2 |\n`;
    const extraHeading = base.replace("## A\n", "## A\n\n### B\n");
    expect(outline(base)).not.toEqual(outline(extraRow));
    expect(outline(base)).not.toEqual(outline(extraHeading));
    expect(outline(base)).toEqual(outline(base));
  });
});
