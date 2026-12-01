# The dev platform

`tools/dev/platform.sh` keeps a whole Quality Data installation running on
this machine for development: the core, PostgreSQL, a lake machine and every
module, installed from the checkouts beside this repository by the agent's
own code, and updated in place by its update engine when a module changes.
No AWS, no ECR, no account.

```sh
# once, and after the agent changes (one build at a time on the machine):
nice -n 19 ionice -c3 cargo build -j 2 -p agent --example module_offline --example update_offline

tools/dev/platform.sh up                 # the default profile (no Trino)
docker exec qd-dev-core-api /usr/local/bin/server admin-access --email you@example.com
                                         # run it yourself: prints the first administrator's one-time link
tools/dev/platform.sh reload docs        # after a change in ../docs
tools/dev/platform.sh status
tools/dev/platform.sh logs observability [-f]
tools/dev/platform.sh down               # stops it; up starts it again
tools/dev/platform.sh down --purge       # removes all of it
```

The web is `https://localhost` (Traefik on 127.0.0.1:443 and :80, which
redirects). Its certificate is self-signed: accept it once in the browser,
or trust `~/.local/state/qd-dev/traefik/web.crt`.

## What `up` makes

| Piece | What runs | From |
| --- | --- | --- |
| core | `qd-dev-core-api`, `-web`, `-traefik`, `-postgres` | the latest core release's images (CI artifacts `image-api`, `image-web` of the tag's commit), `--core-image REF`, or `--core-checkout DIR` (built) |
| lake machine | project `qd-dev-lake`: RustFS, its gate, the admin adapter | lake-rustfs's package, as its node agent would run it |
| modules | one Compose project each, added by the agent (`module_offline add`) | each checkout's working tree |

Modules, in order: `lake-rustfs` (../lake-rustfs; no service on the master),
`observability` (../grafana), `docs` (../docs), `orchestrator`
(../orchestrator/modules/orchestrator), `bi-superset` (../bi-superset).
Without Trino, bi-superset's `sql-query` comes from `qd-dev-sql`, a stand-in
that only sleeps (`tools/dev/sql-query/`). With `--with-trino`:
`engine-trino` (../orchestrator/modules/engine-trino) and `query-trino`
(../query-trino) instead.

The core is `tools/verify/module-core.sh`'s, kept running: the real API with
its migrations, CA, OIDC provider and machine certificates, the real web,
PostgreSQL 16 and Traefik 3.6 with the core's `middlewares.yml` and
`internal.yml` at the release's commit. It has no Dolt, no node agent and
no worker. `--core-image REF` takes a release (`v1.4.0`), a core commit
whose CI images are still kept (a week), or a tag `T` of local images
`qd-api:T` and `qd-web:T`. `--core-checkout DIR` builds both images from a
checkout: heavy (the API is a Rust release build), it waits for no other
compiler first.

A package is made as the module's release makes it (the same files, mode
`u=rwX,go=rX`, owner 0, GNU tar: no pax global header) but from the working
tree, committed or not. Images: the public ones at the digests the modules
pin, pulled once; docs' and bi-superset's built from their Dockerfiles;
orchestrator's (and engine-trino's) Rust binary built in a
`rust:1.90-bookworm` container capped at 2 CPUs and 4 GiB
(`QD_DEV_BUILD_MEMORY`), cached in the volumes `qd-dev-cargo` and
`qd-dev-target-*`, then copied onto the release's distroless base; the lake
adapter's from rustfs's CI artifact of the checkout's commit (built the
same way when there is none).

`reload MODULE` packages the module again (and rebuilds its own image;
`--no-build` keeps it), then runs the update engine as `quality-data-agent
update` does, with the platform's version one patch higher: drain, back
up, put the package, provision, start, check. The lake machine answers the
core's role backups as its node agent would (it dumps the volumes asked and
reports their size and SHA-256), so the backup step passes.

## Hot reload of the core's web

For UI work (the frame, the icons, the menu), point `/` at Vite on this
machine; the API and the modules stay behind the same Traefik:

```sh
tools/dev/platform.sh web-dev on
# then, in a core checkout (yours, or a worktree):
cd apps/web && DEV_HMR_CLIENT_PORT=443 pnpm dev --host 172.17.0.1 --port 5174 --strictPort
# open https://localhost/ ; when done:
tools/dev/platform.sh web-dev off
```

Vite listens on Docker's bridge gateway (`web-dev on` prints the address),
which Traefik reaches as `host.docker.internal`; the hot-reload websocket
goes through 443 (`DEV_HMR_CLIENT_PORT`). Port 5174 (`QD_DEV_VITE_PORT`)
leaves 5173 to the core's own dev stack.

## Names, ports and memory

- Containers, networks, volumes and images are `qd-dev-…` (`qd-dev/…` for
  images), except the Compose projects the agent names itself:
  `quality-data` (the core's PostgreSQL) and each module's (`observability`,
  `docs`, …, with their volumes `observability_grafana-data`, …). `up`
  refuses when one of those projects exists; the verification scripts that
  source `module-core.sh` refuse while `qd-dev-…` containers exist, so a
  verification never cleans the platform away. Networks: `qd-dev-edge`
  (the modules' edge), `qd-dev-db`, `qd-dev-core-net`.
- Ports, on 127.0.0.1 only: 443 and 80 (`QD_DEV_PORT`; any other port has
  no 80), 8444 the internal entry point for the agent
  (`QD_DEV_INTERNAL_PORT`), 8445 the lake's S3 (`QD_DEV_LAKE_PORT`). When
  443 or 80 is taken `up` stops and names who holds it: the core's dev stack
  (`data-quality`) is stopped with `cd ~/compose/calidad && task down`.
  The script never stops another stack.
- Memory: `up` checks `MemAvailable` first and refuses below the profile's
  need (`QD_DEV_MIN_FREE_MB`: 3500 MiB by default, 7000 with Trino).
  Measured: see *Run* below. `status` prints each container's use.
- State: `~/.local/state/qd-dev` (`QD_DEV_HOME`): the installation's root as
  the agent lays it out (root-owned parts), the CA, the packages, the
  images used, the agent's log (`logs agent`). `down --purge` removes it.
- `up`, `reload` and the image builds wait while `rustc`, `cc1plus` or a
  `qs-verify-…` container runs (AGENTS.md: one build at a time).

## Stand-ins

What a development machine changes, in the packages' copies only:

- `data-quality-edge` and `data-quality-db` are `qd-dev-edge` and
  `qd-dev-db` (a dev stack may hold the real names); orchestrator's metrics
  volume is `qd-dev-metrics`.
- `extra_hosts` sending the core's names to `host-gateway` are removed: the
  host's 443 is only on 127.0.0.1 (or another stack's). The core's Traefik
  has those names on `qd-dev-edge` (the web's domain and `qd-dev-master`,
  the machines' name, passed by SNI to the internal entry point, as the
  core's `internal-sni.yml`).
- PostgreSQL has no TLS (`QD_DB_SSLMODE=disable` in those modules' `.env`).
- The lake machine has no node agent: its name resolves to its gate on the
  core's network, Loki and Mimir reach `qd-dev-lake:443` through
  `qd-dev-lake-dns`, and `reload` answers its role backups.
- The join needs a person's session: an invented administrator makes the
  lake's join token and approves it, then is deleted, so the first
  administrator is still yours (`server admin-access`).

## Not yet

- Signing in to a module by OIDC with the domain `localhost`: inside a
  container `localhost` is the container itself, so a module cannot reach
  the issuer `https://localhost`. With `QD_DEV_DOMAIN=qd.localhost` (a
  browser resolves any `*.localhost` to this machine) the modules reach it
  on `qd-dev-edge`.
- Alloy's pushes (host network, to `mimir.`/`loki.` on the host's 443),
  and every `every_machine` service on the lake machine: no node agent.
- `--with-trino`: written, not run yet; the `trino-worker` role of
  query-trino has no machine.

## Run

Not run yet.
