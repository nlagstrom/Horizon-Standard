#!/bin/sh
# Run from a trusted local timer with existing Docker access, never from SSH.
set -eu
umask 027
dir=/run/horizon
install -d -o root -g horizon -m 0750 "$dir"
tmp=$(mktemp "$dir/.counts.XXXXXXXX")
trap 'rm -f -- "$tmp"' EXIT
docker ps --all --format '{{.State}}' > "$tmp"
counts=$(awk 'BEGIN { running=0 } $1=="running" { running++ } END {printf "{\"at\":%d,\"running\":%d,\"total\":%d}", now,running,NR}' now="$(date +%s)" "$tmp")
printf '%s\n' "$counts" > "$tmp"
chgrp horizon "$tmp"
chmod 0640 "$tmp"
mv -f -- "$tmp" "$dir/docker.json"
