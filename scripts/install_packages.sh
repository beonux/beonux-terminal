#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# install_packages.sh PACKAGE... : installs packages of Ubuntu on a machine of the CI. A server that
# hangs is given up after some minutes and asked again. What has arrived is kept, and only the
# download is ever stopped, never the installation.
set -euo pipefail

patient=(-o Acquire::Retries=3 -o Acquire::http::Timeout=20 -o Acquire::https::Timeout=20)

again() {
  local try
  for try in 1 2 3 4; do
    if sudo timeout --kill-after=10 150 "$@"; then
      return 0
    fi
    echo "try $try did not finish: $*" >&2
    sleep 5
  done
  return 1
}

again apt-get "${patient[@]}" update -qq
again apt-get "${patient[@]}" install -y --no-install-recommends --download-only "$@"
sudo apt-get install -y --no-install-recommends "$@"
