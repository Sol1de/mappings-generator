# mc-mappings dataset

Inputs for the [mc-mappings](../../../mc_mappings) table format (schema version 2).

- [`catalog-v1.json`](catalog-v1.json): the Minecraft v1 symbols needed by the mc-bridge API v1
  (`mc_bridge/spec/api-v1.md`, appendix), by Mojang name (1.21, 1.21.11) and MCP name (1.7.10, 1.8,
  1.8.9) and semantic types, with per-version names, types and scopes where versions differ
  ([format](../../spec/formats.md#mc-mappings-dataset)). It is the catalog of mc-mappings
  `data_version` 5 and 6 (`mc_mappings/spec/catalog.md`): 87 classes, 121 fields and 205 methods, of which
  53 / 98 / 78 exist in 1.7.10, 59 / 97 / 105 in 1.8, 59 / 97 / 106 in 1.8.9, 77 / 90 / 175 in 1.21 and
  79 / 90 / 177 in 1.21.11. Changing it means editing this file, regenerating, and a new
  `data_version`.
- [`build-dataset.sh`](build-dataset.sh): generates the seventeen target configurations (1.21 and
  1.21.11 × standard Vanilla/Fabric/Forge, Lunar, Lunar + Fabric; 1.7.10, 1.8 and 1.8.9 × standard
  Vanilla/Forge; 1.8.9 Lunar) and converts them.

```sh
# once per Lunar configuration: launch it in the Lunar launcher, then
mc_mappings_generator scan
# then
consumers/mc_mappings/build-dataset.sh OUT 6
# reproduce later, byte for byte, without network:
consumers/mc_mappings/build-dataset.sh OUT2 6 --offline --locked OUT/mappings/mappings.lock.json
```

Outputs: `OUT/data/`, to copy over mc-mappings `data/`: `catalog.json` (the symbols) and one
directory per configuration, `<version>/<launcher>/<loader>/` (e.g. `1.8.9/lunar/none/`), with
`mappings.json` (its tables) and `provenance.json` (source file hash, upstream inputs with hashes
and licences, runtime-namespace proof); and `OUT/mappings/` (full generated mappings and
reports). The dataset contains runtime names derived from Mojang mappings: see the licence column
of the provenance before redistributing it.
