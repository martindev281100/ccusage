# Pi-Agent and Oh My Pi Data Sources

ccusage can read [pi-agent](https://github.com/badlogic/pi-mono) usage data as one of its supported local data sources. pi-agent is an alternative Claude coding (agent) CLI from [shittycodingagent.ai](https://shittycodingagent.ai).

ccusage also discovers Oh My Pi (OMP) sessions automatically for unified reports. They appear as agent `omp`, with raw model names prefixed by `[omp] ` (for example, `[omp] claude-opus-4-1`). There is no separate `ccusage omp` command; `ccusage pi ...` remains focused on the default pi-agent store.

## What is Pi-Agent?

Pi-agent is a third-party Claude coding (agent) CLI that stores usage data in JSONL format. ccusage analyzes this data alongside its other supported sources.

## Focused Views

```bash
# Recommended
bunx ccusage pi --help

# Alternative package runners
npx ccusage@latest pi --help
pnpm dlx ccusage pi --help
pnpx ccusage pi --help
```

## Data Source

The focused `ccusage pi ...` command reads pi-agent data. Unified reports also discover Oh My Pi sessions:

| Source                     | Default path             | Override                                         |
| -------------------------- | ------------------------ | ------------------------------------------------ |
| pi-agent                   | `~/.pi/agent/sessions/`  | `PI_AGENT_DIR`, `--pi-path`, or `--pi-agent-dir` |
| Oh My Pi (unified reports) | `~/.omp/agent/sessions/` | `PI_CONFIG_DIR` or `PI_CODING_AGENT_DIR`         |

Both `PI_AGENT_DIR` and `--pi-path` can be one sessions directory or a comma-separated list of sessions directories. Each path is read as the sessions store itself, so a project directory named `sessions` inside it is just another project.

To point at a pi agent directory such as `~/.pi/agent` instead, use `--pi-agent-dir` (or `pi.defaults.piAgentDir` in the config file). It also accepts a comma-separated list, and ccusage reads each directory's `sessions` store. When `--pi-path` and `--pi-agent-dir` are both set, ccusage reads both; either one replaces `PI_AGENT_DIR` and the default path.

Oh My Pi discovery uses the default config root `~/.omp`. `PI_CONFIG_DIR` defaults to `.omp` and is joined under `$HOME`; a leading slash in its value does not make it absolute. Unified reports check the existing `agent/sessions/` directory under that config root. `PI_CODING_AGENT_DIR` adds another root, with `sessions/` appended; relative values resolve from the current working directory.

Unified reports also check existing profile session roots under `<config-root>/profiles/<name>/agent/sessions/`. On Linux and macOS, if `$XDG_DATA_HOME/omp` exists, ccusage also checks its `sessions/` directory and existing `profiles/<name>/sessions/` directories as migrated OMP data. These default and XDG roots are still checked when `PI_CODING_AGENT_DIR` is set. Profile names found under either root are included whether or not that profile is currently active.

Oh My Pi is included automatically when ccusage finds its session directories. You do not need to configure a named store for the default location. Existing `pi.stores[]` entries remain supported; an explicit `omp` entry is useful for compatibility with existing setups or to select an alternate OMP root:

```json
{
	"$schema": "https://ccusage.com/config-schema.json",
	"pi": {
		"stores": [
			{
				"name": "omp",
				"path": "~/.omp/agent/sessions"
			}
		]
	}
}
```

An explicit `pi.stores[]` entry named `omp` suppresses automatic OMP discovery and uses the configured path instead. Other explicit stores and the default Pi source take precedence when their paths overlap the automatically discovered OMP path, preventing duplicate usage. Named store paths can be comma-separated lists of sessions directories; missing paths are treated as empty, while paths configured to overlap the default `pi` store or another explicit named store — including nested paths — are rejected. Explicit stores are loaded in unified reports (`ccusage daily`, `monthly`, `weekly`, or `session`) alongside the default `pi` agent.

### OMP Session Format and Scope

ccusage reads Oh My Pi's local JSONL session files. Supported format details include the fixed title slot that can precede the session header, billable top-level `model_usage` entries, the `activeLeafId` branch pointer, and `parentSession` references stored as opaque IDs or paths. When a session records both provider and model, ccusage uses the pair for provider-specific pricing when a matching price is available. See the [Oh My Pi session format reference](https://omp.sh/docs/session-format).

Model calls outside the conversation, such as title generation and judges, count in every Pi-format store when they are recorded as `model_usage` entries. The `tokensBefore` value in a `compaction` entry describes context before compaction; it is metadata, not billable usage, and is not added to report totals. ccusage reads local `.jsonl` files only. SQLite or Redis-backed session storage and compressed `.jsonl.gz` archives are outside the supported input format.

For custom Pi models, add a [`pricingOverrides` entry](/guide/config-files#pricing-overrides) keyed by the model label, such as `[pi] my-custom-model` or `[omp] my-custom-model` for a named store. When a record names its provider, a `provider/model` key such as `openai/gpt-5` can price that route exactly. In the default `auto` mode, an explicit override calculates cost from tokens even when Pi recorded a zero cost. Use `--mode display` to show Pi's recorded cost instead.

## Report Views

```bash
# Show daily pi-agent usage
ccusage pi daily

# Show weekly pi-agent usage
ccusage pi weekly

# Show monthly pi-agent usage
ccusage pi monthly

# Show session-based pi-agent usage
ccusage pi session

# JSON output for automation
ccusage pi daily --json

# Custom pi-agent path
ccusage pi daily --pi-path /path/to/sessions

# Multiple pi-agent paths
ccusage pi daily --pi-path /path/to/sessions,/archive/pi/sessions

# Read the sessions store of a pi agent directory
ccusage pi daily --pi-agent-dir ~/.pi/agent

# Filter by date range
ccusage pi daily --since 2026-05-01 --until 2026-05-16

# Show model breakdown
ccusage pi daily --breakdown
```

## Environment Variables

| Variable              | Description                                                                                                   |
| --------------------- | ------------------------------------------------------------------------------------------------------------- |
| `PI_AGENT_DIR`        | Custom path, or comma-separated paths, to pi-agent sessions directories (not agent directories)               |
| `PI_CONFIG_DIR`       | Oh My Pi config root name, joined under `$HOME` (default `.omp`)                                               |
| `PI_CODING_AGENT_DIR` | Additional Oh My Pi agent directory whose `sessions` store unified reports read                                |
| `LOG_LEVEL`           | `0` hides aggregated warnings, progress, and table titles ([details](/guide/environment-variables#log-level)) |

## Daily View

This view shows daily usage from pi-agent.

```bash
# Recommended (fastest)
bunx ccusage pi daily

# Using npx
npx ccusage@latest pi daily
```

### Options

| Flag             | Short | Description                                                                                   |
| ---------------- | ----- | --------------------------------------------------------------------------------------------- |
| `--since`        |       | Start date filter (YYYY-MM-DD or YYYYMMDD)                                                    |
| `--until`        |       | End date filter (YYYY-MM-DD or YYYYMMDD)                                                      |
| `--timezone`     | `-z`  | Override timezone for date grouping                                                           |
| `--json`         |       | Emit structured JSON instead of a table                                                       |
| `--breakdown`    | `-b`  | Show per-model token breakdown                                                                |
| `--pi-path`      |       | Custom path, or comma-separated paths, to pi-agent sessions directories                       |
| `--pi-agent-dir` |       | Custom path, or comma-separated paths, to pi agent directories whose `sessions` store is read |
| `--order`        |       | Sort order: `asc` (default) or `desc`                                                         |

### Example Output

`ccusage pi daily` on the fixture data:

```text
┌────────────┬─────────────────────────┬───────────┬───────────┬───────────────┬─────────────┬───────────────┬─────────────┐
│ Date       │ Models                  │     Input │    Output │  Cache Create │  Cache Read │  Total Tokens │  Cost (USD) │
├────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ 2025-12-27 │ - [pi] gpt-5            │     5,412 │       542 │         1,134 │         443 │         7,531 │       $3.38 │
│            │ - [pi] pi-mystery-1     │           │           │               │             │               │             │
│            │ - [pi] pi-mystery-2     │           │           │               │             │               │             │
├────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ 2025-12-30 │ - [pi] claude-opus-4    │     2,070 │       450 │           400 │       8,000 │        10,920 │       $1.17 │
│            │ - [pi] claude-sonnet-4  │           │           │               │             │               │             │
├────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ 2025-12-31 │ - [pi] claude-haiku-4-5 │     2,550 │       956 │           501 │      19,006 │        23,013 │       $4.02 │
│            │ - [pi] claude-sonnet-4  │           │           │               │             │               │             │
├────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ 2026-01-01 │ - [pi] claude-haiku-4-5 │     1,915 │     1,185 │           200 │      11,000 │        14,550 │       $0.05 │
│            │ - [pi] claude-opus-4    │           │           │               │             │               │             │
│            │ - [pi] claude-sonnet-4  │           │           │               │             │               │             │
│            │ - [pi] gpt-5            │           │           │               │             │               │             │
│            │ - [pi] pi-mystery-1     │           │           │               │             │               │             │
├────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ 2026-01-02 │ - [pi] claude-haiku-4-5 │     3,620 │       963 │             0 │       6,000 │        10,583 │       $0.50 │
│            │ - [pi] claude-opus-4    │           │           │               │             │               │             │
│            │ - [pi] claude-sonnet-4  │           │           │               │             │               │             │
│            │ - [pi] gpt-5            │           │           │               │             │               │             │
├────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ Total      │                         │    15,567 │     4,096 │         2,235 │      44,449 │        66,597 │       $9.12 │
└────────────┴─────────────────────────┴───────────┴───────────┴───────────────┴─────────────┴───────────────┴─────────────┘
```

### JSON Output

Use `--json` for automation and scripting:

```bash
ccusage pi daily --json
```

This excerpt keeps one row; `totals` covers the complete report. Model names carry the `[pi]` prefix, and `storedCost` is the part of `cost` that pi-agent recorded itself:

```json
{
	"daily": [
		{
			"cacheCreationTokens": 400,
			"cacheReadTokens": 8000,
			"date": "2025-12-30",
			"inputTokens": 2070,
			"modelBreakdowns": [
				{
					"cacheCreationTokens": 0,
					"cacheReadTokens": 0,
					"cost": 1.1,
					"inputTokens": 270,
					"modelName": "[pi] claude-opus-4-20250514",
					"outputTokens": 90,
					"storedCost": 1.1
				},
				{
					"cacheCreationTokens": 400,
					"cacheReadTokens": 8000,
					"cost": 0.07,
					"inputTokens": 1800,
					"modelName": "[pi] claude-sonnet-4-20250514",
					"outputTokens": 360,
					"storedCost": 0.07
				}
			],
			"modelsUsed": ["[pi] claude-sonnet-4-20250514", "[pi] claude-opus-4-20250514"],
			"outputTokens": 450,
			"totalCost": 1.17,
			"totalTokens": 10920
		}
	],
	"totals": {
		"cacheCreationTokens": 2235,
		"cacheReadTokens": 44449,
		"inputTokens": 15567,
		"outputTokens": 4096,
		"totalCost": 9.11883435,
		"totalTokens": 66597,
		"unpricedModels": ["[pi] pi-mystery-1", "[pi] pi-mystery-2"]
	}
}
```

### Date Filtering

Filter to a specific date range:

```bash
# Last week
ccusage pi daily --since 2026-05-09 --until 2026-05-16

# Single day
ccusage pi daily --since 2026-05-16 --until 2026-05-16
```

## Monthly View

This view shows monthly usage from pi-agent.

```bash
# Recommended (fastest)
bunx ccusage pi monthly

# Using npx
npx ccusage@latest pi monthly
```

### Options

| Flag             | Short | Description                                                                                   |
| ---------------- | ----- | --------------------------------------------------------------------------------------------- |
| `--since`        |       | Start date filter (YYYY-MM-DD or YYYYMMDD)                                                    |
| `--until`        |       | End date filter (YYYY-MM-DD or YYYYMMDD)                                                      |
| `--timezone`     | `-z`  | Override timezone for date grouping                                                           |
| `--json`         |       | Emit structured JSON instead of a table                                                       |
| `--breakdown`    | `-b`  | Show per-model token breakdown                                                                |
| `--pi-path`      |       | Custom path, or comma-separated paths, to pi-agent sessions directories                       |
| `--pi-agent-dir` |       | Custom path, or comma-separated paths, to pi agent directories whose `sessions` store is read |
| `--order`        |       | Sort order: `asc` (default) or `desc`                                                         |

### Example Output

`ccusage pi monthly` on the fixture data:

```text
┌──────────┬─────────────────────────┬───────────┬───────────┬───────────────┬─────────────┬───────────────┬─────────────┐
│ Month    │ Models                  │     Input │    Output │  Cache Create │  Cache Read │  Total Tokens │  Cost (USD) │
├──────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ 2025-12  │ - [pi] claude-haiku-4-5 │    10,032 │     1,948 │         2,035 │      27,449 │        41,464 │       $8.57 │
│          │ - [pi] claude-opus-4    │           │           │               │             │               │             │
│          │ - [pi] claude-sonnet-4  │           │           │               │             │               │             │
│          │ - [pi] gpt-5            │           │           │               │             │               │             │
│          │ - [pi] pi-mystery-1     │           │           │               │             │               │             │
│          │ - [pi] pi-mystery-2     │           │           │               │             │               │             │
├──────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ 2026-01  │ - [pi] claude-haiku-4-5 │     5,535 │     2,148 │           200 │      17,000 │        25,133 │       $0.55 │
│          │ - [pi] claude-opus-4    │           │           │               │             │               │             │
│          │ - [pi] claude-sonnet-4  │           │           │               │             │               │             │
│          │ - [pi] gpt-5            │           │           │               │             │               │             │
│          │ - [pi] pi-mystery-1     │           │           │               │             │               │             │
├──────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┤
│ Total    │                         │    15,567 │     4,096 │         2,235 │      44,449 │        66,597 │       $9.12 │
└──────────┴─────────────────────────┴───────────┴───────────┴───────────────┴─────────────┴───────────────┴─────────────┘
```

### JSON Output

Use `--json` for automation and scripting:

```bash
ccusage pi monthly --json
```

Returns the same fields as the [daily JSON](#json-output), with `month` in place of `date`.

### Filtering by Date Range

You can filter the data to specific months:

```bash
# Current year only
ccusage pi monthly --since 2026-05-01

# Specific quarter
ccusage pi monthly --since 2026-01-01 --until 2026-03-31
```

## Session View

This view shows usage grouped by project and session ID. Sessions in different projects remain separate even when their IDs match.

```bash
# Recommended (fastest)
bunx ccusage pi session

# Using npx
npx ccusage@latest pi session
```

### Options

| Flag             | Short | Description                                                                                   |
| ---------------- | ----- | --------------------------------------------------------------------------------------------- |
| `--since`        |       | Start date filter (YYYY-MM-DD or YYYYMMDD)                                                    |
| `--until`        |       | End date filter (YYYY-MM-DD or YYYYMMDD)                                                      |
| `--timezone`     | `-z`  | Override timezone for date grouping                                                           |
| `--json`         |       | Emit structured JSON instead of a table                                                       |
| `--breakdown`    | `-b`  | Show per-model token breakdown                                                                |
| `--pi-path`      |       | Custom path, or comma-separated paths, to pi-agent sessions directories                       |
| `--pi-agent-dir` |       | Custom path, or comma-separated paths, to pi agent directories whose `sessions` store is read |
| `--order`        |       | Sort by cost: `desc` (default) or `asc`                                                       |

### Example Output

This excerpt keeps two project sessions with the same ID and the Total row; the other sessions are omitted:

```text
┌────────────────────────┬─────────────────────────┬───────────┬───────────┬───────────────┬─────────────┬───────────────┬─────────────┬───────────────┐
│ Session                │ Models                  │     Input │    Output │  Cache Create │  Cache Read │  Total Tokens │  Cost (USD) │ Last Activity │
├────────────────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┼───────────────┤
│ sess-beta-shared       │ - [pi] claude-opus-4    │       550 │       140 │            50 │       2,000 │         2,740 │       $0.21 │ 2025-12-30    │
│                        │ - [pi] claude-sonnet-4  │           │           │               │             │               │             │               │
├────────────────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┼───────────────┤
│ sess-beta-shared       │ - [pi] claude-sonnet-4  │       400 │        80 │            50 │       2,000 │         2,530 │       $0.01 │ 2025-12-30    │
├────────────────────────┼─────────────────────────┼───────────┼───────────┼───────────────┼─────────────┼───────────────┼─────────────┼───────────────┤
│ Total                  │                         │    15,567 │     4,096 │         2,235 │      44,449 │        66,597 │       $9.12 │               │
└────────────────────────┴─────────────────────────┴───────────┴───────────┴───────────────┴─────────────┴───────────────┴─────────────┴───────────────┘
```

### Session Identification

The Session column shows the session ID, shortened with `…` when the table is wider than the terminal; `sessionId` in the JSON output always holds the full ID. In JSON output, `projectPath` holds the project folder name from `~/.pi/agent/sessions/{project}/`. When projects share a session ID, the table shows separate rows with that same ID; use `--json` and `projectPath` to distinguish them.

### JSON Output

Use `--json` for detailed session data:

```bash
ccusage pi session --json
```

This excerpt keeps those two project sessions; `totals` covers the complete report. Each row carries its `sessionId`, `projectPath`, `firstActivity`, and `lastActivity`:

```json
{
	"sessions": [
		{
			"cacheCreationTokens": 50,
			"cacheReadTokens": 2000,
			"firstActivity": "2025-12-30T08:10:00.000Z",
			"inputTokens": 550,
			"lastActivity": "2025-12-30T20:10:00.000Z",
			"modelBreakdowns": [
				{
					"cacheCreationTokens": 0,
					"cacheReadTokens": 0,
					"cost": 0.2,
					"inputTokens": 150,
					"modelName": "[pi] claude-opus-4-20250514",
					"outputTokens": 60,
					"storedCost": 0.2
				},
				{
					"cacheCreationTokens": 50,
					"cacheReadTokens": 2000,
					"cost": 0.01,
					"inputTokens": 400,
					"modelName": "[pi] claude-sonnet-4-20250514",
					"outputTokens": 80,
					"storedCost": 0.01
				}
			],
			"modelsUsed": ["[pi] claude-sonnet-4-20250514", "[pi] claude-opus-4-20250514"],
			"outputTokens": 140,
			"projectPath": "--Users-dev-beta--",
			"sessionId": "sess-beta-shared",
			"totalCost": 0.21000000000000002,
			"totalTokens": 2740
		},
		{
			"cacheCreationTokens": 50,
			"cacheReadTokens": 2000,
			"firstActivity": "2025-12-30T08:10:00.000Z",
			"inputTokens": 400,
			"lastActivity": "2025-12-30T08:10:00.000Z",
			"modelBreakdowns": [
				{
					"cacheCreationTokens": 50,
					"cacheReadTokens": 2000,
					"cost": 0.01,
					"inputTokens": 400,
					"modelName": "[pi] claude-sonnet-4-20250514",
					"outputTokens": 80,
					"storedCost": 0.01
				}
			],
			"modelsUsed": ["[pi] claude-sonnet-4-20250514"],
			"outputTokens": 80,
			"projectPath": "--Users-dev-alpha--",
			"sessionId": "sess-beta-shared",
			"totalCost": 0.01,
			"totalTokens": 2530
		}
	],
	"totals": {
		"cacheCreationTokens": 2235,
		"cacheReadTokens": 44449,
		"inputTokens": 15567,
		"outputTokens": 4096,
		"totalCost": 9.11883435,
		"totalTokens": 66597,
		"unpricedModels": ["[pi] pi-mystery-1", "[pi] pi-mystery-2"]
	}
}
```

### Filtering Sessions

Filter entries by date before grouping them into sessions. Session totals include only usage inside the selected window:

```bash
# Session usage on one day
ccusage pi session --since 2026-05-16 --until 2026-05-16

# Session usage since a date
ccusage pi session --since 2026-05-09
```

## Related

- [ccusage](https://github.com/ccusage/ccusage) - Main usage analysis tool for coding (agent) CLIs
- [pi-agent](https://github.com/badlogic/pi-mono) - Alternative Claude coding (agent) CLI
