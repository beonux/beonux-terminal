#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Starts the starter as a script does that ends with `&`. It is no file that a test writes, as a
# file that was just written may still be busy.
trap '' INT QUIT
exec "$REAL_STARTER" "$@"
