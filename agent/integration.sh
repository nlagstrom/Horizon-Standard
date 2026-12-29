#!/bin/bash
# Only run in an ephemeral GitHub-hosted runner.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
for path in /etc/horizon-agent.json /run/horizon /var/lib/horizon; do
  [[ ! -e "$path" ]]
done
sudo groupadd horizon
sudo install -d /var/lib/horizon
date +%s | sudo tee /var/lib/horizon/last-success >/dev/null
sudo sh docker-counts.sh
sudo chmod 755 /run/horizon
sudo chmod 644 /run/horizon/docker.json
sudo tee /etc/horizon-agent.json >/dev/null <<'JSON'
{"security":["unavailable-example.service"],"services":["systemd-journald.service"],"prometheus":true,"prometheus_url":"http://127.0.0.1:19090/prom/"}
JSON
python3 - <<'PY' &
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs,urlsplit
import json
class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        assert self.path.startswith("/prom/api/v1/query?")
        q = parse_qs(urlsplit(self.path).query)['query'][0]
        labels = {'alertname':'TestAlert'} if 'ALERTS' in q else {'job':'TestProbe'}
        data = {'resultType':'vector','result':[{'metric':labels,'value':[0,'1']}]}
        self.send_response(200)
        self.end_headers()
        self.wfile.write(json.dumps({'status':'success','data':data}).encode())
HTTPServer(('127.0.0.1',19090),Handler).serve_forever()
PY
pid=$!
trap 'kill "$pid" || true' EXIT
target/release/horizon-agent --snapshot | jq -e '.window >= 3 and .counters.boot > 0 and (.counters.cpu|length==2) and .prometheus == true and (.alerts | index("TestAlert") != null) and (.alerts | index("unavailable-example.service") != null) and (.checks | any(.name=="TestProbe" and .ok==true)) and (.checks | any(.name=="systemd-journald.service" and .ok==true)) and (.backup>0) and (.docker|length==2)'
