#!/usr/bin/env bash
# Fetches The Open Group's ArchiMate 3.1 exchange format schema into
# target/archimate-xsd, where the test suite reads it. The schema is not
# kept in this repository. The copy is changed in one way only: its import
# of the XML namespace schema points at the file beside it, so validation
# needs no network.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
into="$root/target/archimate-xsd"
mkdir -p "$into"
curl -fsSL -o "$into/archimate3_Model.xsd" https://www.opengroup.org/xsd/archimate/3.1/archimate3_Model.xsd
curl -fsSL -o "$into/xml.xsd" https://www.w3.org/2001/xml.xsd
sed -i.orig 's|schemaLocation="http://www.w3.org/2001/xml.xsd"|schemaLocation="xml.xsd"|' "$into/archimate3_Model.xsd"
rm -f "$into/archimate3_Model.xsd.orig"
grep -q 'version="3.1"' "$into/archimate3_Model.xsd"
echo "fetched the ArchiMate 3.1 exchange schema into $into"
