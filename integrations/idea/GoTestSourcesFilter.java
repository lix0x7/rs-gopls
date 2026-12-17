package local.rsgopls;

import com.intellij.openapi.project.Project;
import com.intellij.openapi.roots.TestSourcesFilter;
import com.intellij.openapi.vfs.VirtualFile;

public final class GoTestSourcesFilter extends TestSourcesFilter {
    @Override
    public boolean isTestSource(VirtualFile file, Project project) {
        return !file.isDirectory() && file.getName().endsWith("_test.go");
    }
}
