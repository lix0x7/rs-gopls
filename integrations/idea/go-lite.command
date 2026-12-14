#!/bin/bash
set -euo pipefail
export PATH="/opt/homebrew/bin:$PATH"
app="/Applications/IntelliJ IDEA Community 2026.3.app/Contents"
profile=IdeaGoLite263
config="$HOME/Library/Application Support/JetBrains/$profile"
cache="$HOME/Library/Caches/JetBrains/$profile"
logs="$HOME/Library/Logs/JetBrains/$profile"
mkdir -p "$config" "$cache" "$logs"

# 只在独立的 Go 配置首次启动时关闭 JVM 生态插件，不影响默认 IDEA。
if [[ ! -e "$config/disabled_plugins.txt" ]]; then
    cat > "$config/disabled_plugins.txt" <<'PLUGINS'
org.jetbrains.plugins.kotlin.jupyter
com.intellij.compose
com.android.tools.gradle.dcl
org.jetbrains.kotlin
org.jetbrains.plugins.gradle
org.jetbrains.idea.maven
org.intellij.groovy
PLUGINS
fi

# 从当前安装版本继承运行时参数，项目中仍可显式指定 JDK。
export IDEA_VM_OPTIONS="$config/go-lite.vmoptions"
tmp=$(mktemp "$config/go-lite.XXXXXX")
{
    sed '/^-Xmx/d' "$app/bin/idea.vmoptions"
    cat <<OPTIONS

-Didea.config.path=$config
-Didea.system.path=$cache
-Didea.plugins.path=$config/plugins
-Didea.log.path=$logs
-Dide.experimental.ui.onboarding=false
-Dunknown.sdk.auto=false
-Djdk.auto.setup=false
-XX:TieredStopAtLevel=1
-XX:ActiveProcessorCount=4
-Xmx2048m
-XX:+UseG1GC
OPTIONS
} > "$tmp"
mv "$tmp" "$IDEA_VM_OPTIONS"
exec "$app/MacOS/idea" "$@"
