#!/bin/sh
# Print the Veyl version. Its only place is [workspace.package] in Cargo.toml.
sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$(dirname "$0")/../Cargo.toml"
