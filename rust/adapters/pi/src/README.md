# Pi-Agent and Oh My Pi Sources

Data sources:

```text
pi-agent: ${PI_AGENT_DIR:-~/.pi/agent/sessions/}
Oh My Pi (unified reports): ~/.omp/agent/sessions/
```

Unified reports also discover Oh My Pi sessions automatically as agent `omp`; raw model labels use the `[omp] ` prefix. This does not add a `ccusage omp` command: `ccusage pi ...` remains focused on pi-agent.

`PI_CONFIG_DIR` defaults to `.omp` and is joined under `$HOME`; a leading slash in its value does not make it absolute. Unified reports include the default agent directory at `<config-root>/agent/sessions/`. `PI_CODING_AGENT_DIR` adds another agent root, with `sessions/` appended; relative values resolve from the current working directory. Existing profile roots under `<config-root>/profiles/<name>/agent/sessions/` are included. On Linux and macOS, an existing `$XDG_DATA_HOME/omp` also contributes `sessions/` and existing `profiles/<name>/sessions/` roots, even when `PI_CODING_AGENT_DIR` is set.

Commands:

```sh
ccusage pi daily
ccusage pi monthly
ccusage pi session
ccusage pi daily --json
ccusage pi daily --pi-path /path/to/sessions
ccusage pi daily --pi-agent-dir ~/.pi/agent
```

Counted records: assistant messages
(`{"type":"message","message":{"role":"assistant","model",...,"usage"}}`) and
omp `model_usage` entries (`{"type":"model_usage","model",...,"usage"}`), which
omp writes for model calls outside the transcript such as title generation and
judges. Both read tokens and `usage.cost.total` the same way, and both take part
in the fork-replay matching below. When a record carries `provider` and `model`,
the `provider/model` pair is tried for exact provider-specific pricing before
the bare model fallback.

Cost rules: `--mode display` uses the `usage.cost.total` value from the session.
In the default `auto` mode, an explicit `pricingOverrides` entry for the
prefixed, bare, or provider-qualified model name recalculates cost from tokens, even when the session
contains a display cost of zero. Without an override, Auto keeps a valid stored
cost and calculates from tokens only when that cost is missing or invalid.

The default store is named `pi` and follows the same parsing and pricing rules
as configured stores. `PI_AGENT_DIR`, `--pi-path`, `pi.defaults.piPath`, and
`pi.stores[].path` name store roots directly, even when a root contains a
project directory called `sessions`. `--pi-agent-dir` and
`pi.defaults.piAgentDir` name Pi agent directories, whose store root is their
`sessions` child. Project names use the
first directory beneath the store root; files directly in the root have project
`unknown`.

Forked session files may replay the usage history of their parent. For linked
tree-format sessions, the parent candidate follows the active root-to-leaf path
rather than physical JSONL order; `activeLeafId` replays omp's leaf selection,
with a missing reference falling back to the newest self-selecting entry.
Abandoned sibling and disconnected-root branches stay counted in the parent.
Full omp forks copy the whole parent file, so the parent's physical JSONL order
is also tried and the longer matching prefix is removed. The candidate includes
only raw records at or before the child fork timestamp. The loader removes only
a leading prefix that matches that candidate, and only when the parent file was
discovered in the same store. A `parentSession`
value that matches no discovered file and holds no directory component resolves
to the session header with that `id`, which is how omp names a fork's parent; a
fixed-width `title` line before the session header does not hide the header.
Matching includes the provider, API, role, timestamp, model, all token fields, the effective
total-token fallback, and the effective billed cost in Display or Auto mode.
omp `/tan` clones copy the parent with zero cost, so records inside their
inherited prefix match without the billed cost. The prefix ends at the header's
`inheritedThroughEntryId` entry, or, when the header has none, before the last
`tan-fork-boundary` custom entry; a header marker naming an entry the file does
not hold marks no prefix. The first mismatch and all later records remain in
the child session. Missing, malformed, self-referential, or cyclic lineage is
left unchanged so usage is not discarded speculatively.

With `--since`, a session file last changed more than a day before the since
date has only its header read. That keeps the lineage valid, so a recent
grandchild still drops the usage it replays from its recent parent.

pi-subagents writes derived debug transcripts under `subagent-artifacts/`
directories inside the sessions tree. Those transcripts duplicate calls already
recorded in the primary session files, so the loader skips any `.jsonl` file
with a `subagent-artifacts/` path segment. `run-*/` fresh-context child
sessions are the primary record for those children and keep counting.
