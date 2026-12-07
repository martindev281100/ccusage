# ccusage-adapter-pi

The Pi adapter: it turns Pi agent stores, including additional named stores from the config file
and automatically discovered Oh My Pi sessions, into the usage entries the reports render.

## Data source

- Pi focused reports read `${PI_AGENT_DIR:-~/.pi/agent/sessions}`, or `--pi-path` / `--pi-agent-dir`, plus configured `pi.stores[]` entries in unified reports.
- Unified reports also discover Oh My Pi sessions automatically as the synthetic named store `omp`.

The synthetic `omp` store is included in unified reports only. It prefixes raw model labels with `[omp] `; the focused `ccusage pi ...` command remains specific to pi-agent.

The default OMP session root is `~/.omp/agent/sessions`. `PI_CONFIG_DIR` defaults to `.omp` and is joined under the home directory. `PI_CODING_AGENT_DIR` adds another agent root with `sessions/` appended; relative values resolve from the working directory. Unified reports continue to discover the default and existing profile roots and, on Linux or macOS, existing migrated roots under `$XDG_DATA_HOME/omp` when this override is set.

The OMP reader consumes local `.jsonl` session files, including top-level `model_usage` entries. It ignores compaction `tokensBefore` metadata and does not read SQLite or Redis-backed session storage or compressed `.jsonl.gz` archives.

Record shapes, token mapping, and cost rules are documented in [`src/README.md`](src/README.md).

## Build layer

Built in the `adapters` Crane artifact layer.
