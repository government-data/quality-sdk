#!/usr/bin/env bash
# Checks how a module's container reads its copy of the machine's
# certificate (decision 0013, ruling C1), before the agent and the node
# agent build on it. Local only: invented files, no account.
#
# The copy as the agents lay it out: a folder owned by uid 1000, mode 0500,
# with `ca.crt` (0444) and `machine.pem` (0400) owned by uid 1000 (made by a
# root helper container), bind mounted read-only at /run/qd-node:
#
#   1. A container running as uid 1000 lists the folder and reads both.
#   2. One running as uid 1001 can neither list the folder nor read
#      `machine.pem` (the folder's 0500 refuses it).
#   3. A new `machine.pem` written aside in the host folder and renamed over
#      the old one is seen by the running container (the folder, not the
#      file, is mounted).
#
# Its containers and the root-owned files are removed on exit, also on
# failure. Run alone: no build at the same time (AGENTS.md).
#
#   tools/verify/machine-copy.sh
#
# Environment: QD_IMAGE, a local image (default alpine:3).
# Needs: docker; not run as root.

set -euo pipefail

IMAGE="${QD_IMAGE:-alpine:3}"
NAME="qs-verify-machine-copy-$(date -u +%Y%m%dt%H%M%Sz)-$RANDOM"
WORK="$(mktemp -d)"
COPY="$WORK/module/machine"
FAILED=0

record() { # record PASS|FAIL name
  echo "$1  $2"
  if [[ "$1" == FAIL ]]; then FAILED=1; fi
}

as_root() {
  docker run --rm --network none --user 0:0 -v "$WORK:$WORK" "$IMAGE" sh -c "$1"
}

in_copy() { # in_copy uid command
  docker run --rm --network none --user "$1:$1" -v "$COPY:/run/qd-node:ro" "$IMAGE" sh -c "$2"
}

# shellcheck disable=SC2329 # invoked by the EXIT trap below
cleanup() {
  local rc=$?
  set +e
  docker rm -f "$NAME" >/dev/null 2>&1
  as_root "rm -rf '$WORK/module'" >/dev/null 2>&1
  rm -rf "$WORK"
  exit "$rc"
}
trap cleanup EXIT

[[ "$(id -u)" != 0 ]] || { echo "ERROR: not as root" >&2; exit 1; }

as_root "mkdir -p '$COPY' && printf 'ca\n' > '$COPY/ca.crt' && printf 'one\n' > '$COPY/machine.pem' \
  && chown 1000:1000 '$COPY' '$COPY/ca.crt' '$COPY/machine.pem' \
  && chmod 0500 '$COPY' && chmod 0444 '$COPY/ca.crt' && chmod 0400 '$COPY/machine.pem'"

if [[ "$(in_copy 1000 'ls /run/qd-node | tr "\n" " "; cat /run/qd-node/machine.pem')" == "ca.crt machine.pem one" ]]; then
  record PASS "uid 1000 lists the copy and reads machine.pem"
else
  record FAIL "uid 1000 lists the copy and reads machine.pem"
fi

if in_copy 1001 'cat /run/qd-node/machine.pem' >/dev/null 2>&1 \
  || in_copy 1001 'ls /run/qd-node' >/dev/null 2>&1; then
  record FAIL "uid 1001 is refused the folder and machine.pem"
else
  record PASS "uid 1001 is refused the folder and machine.pem"
fi

docker run -d --name "$NAME" --network none --user 1000:1000 -v "$COPY:/run/qd-node:ro" "$IMAGE" sleep 60 >/dev/null
as_root "printf 'two\n' > '$COPY/.machine.pem.next' && chown 1000:1000 '$COPY/.machine.pem.next' \
  && chmod 0400 '$COPY/.machine.pem.next' && mv '$COPY/.machine.pem.next' '$COPY/machine.pem'"
if [[ "$(docker exec "$NAME" cat /run/qd-node/machine.pem)" == "two" ]]; then
  record PASS "a machine.pem renamed over in the host folder is seen in the running container"
else
  record FAIL "a machine.pem renamed over in the host folder is seen in the running container"
fi

docker version --format 'Docker {{.Server.Version}}'
echo "image $IMAGE $(docker image inspect --format '{{index .RepoDigests 0}}' "$IMAGE" 2>/dev/null || true)"
exit "$FAILED"
