#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
exec timeout 3 bash -ec '
exec 3<>/dev/tcp/127.0.0.1/8080
printf "GET /api/v1/ready HTTP/1.0\r\nHost: localhost\r\n\r\n" >&3
IFS= read -r status <&3
[[ "$status" == "HTTP/1.0 200"* ]]
'
