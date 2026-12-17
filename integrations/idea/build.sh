#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
idea="${IDEA_HOME:-/Applications/IntelliJ IDEA Community 2026.3.app/Contents}"
lsp=${1:?Pass the unpacked LSP4IJ 0.30.3 directory}
out=../../target/idea
plugin=$out/rs-gopls-idea
mkdir -p "$out/classes" "$plugin/lib" "$plugin/bin"
"$idea/jbr/Contents/Home/bin/javac" -proc:none --release 21 -cp "$idea/lib/*:$lsp/lib/*" -d "$out/classes" GoServerFactory.java GoNavigation.java GoTestSourcesFilter.java
jar cf "$plugin/lib/rs-gopls-idea.jar" -C "$out/classes" local META-INF/plugin.xml
install -m 755 ../../target/release/rs-gopls "$plugin/bin/"
cp ../../LICENSE-{APACHE,MIT} "$plugin/"
(cd "$out" && zip -q -r rs-gopls-idea.zip rs-gopls-idea)
