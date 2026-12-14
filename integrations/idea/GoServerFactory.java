package local.rsgopls;

import com.intellij.ide.plugins.PluginManagerCore;
import com.intellij.openapi.extensions.PluginId;
import com.intellij.openapi.project.Project;
import com.redhat.devtools.lsp4ij.LanguageServerFactory;
import com.redhat.devtools.lsp4ij.server.ProcessStreamConnectionProvider;
import com.redhat.devtools.lsp4ij.server.StreamConnectionProvider;
import java.util.List;
import java.util.Map;
import java.util.Objects;

public final class GoServerFactory implements LanguageServerFactory {
    @Override
    public StreamConnectionProvider createConnectionProvider(Project project) {
        // 只启动插件随附的二进制，避免在项目目录查找可执行文件。
        var plugin = Objects.requireNonNull(PluginManagerCore.getPlugin(PluginId.getId("local.rsgopls.idea")));
        var binary = plugin.getPluginPath().resolve("bin/rs-gopls");
        var prewarm = System.getenv().getOrDefault("RS_GOPLS_PREWARM_TESTS", "0");
        return new ProcessStreamConnectionProvider(List.of(binary.toString()), project.getBasePath(),
                Map.of("RS_GOPLS_PREWARM_TESTS", prewarm)) {};
    }
}
