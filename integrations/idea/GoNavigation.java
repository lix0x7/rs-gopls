package local.rsgopls;

import com.intellij.icons.AllIcons;
import com.intellij.openapi.Disposable;
import com.intellij.openapi.actionSystem.AnAction;
import com.intellij.openapi.actionSystem.AnActionEvent;
import com.intellij.openapi.actionSystem.ActionManager;
import com.intellij.openapi.actionSystem.CustomShortcutSet;
import com.intellij.openapi.editor.ex.EditorEx;
import com.intellij.ui.awt.RelativePoint;
import com.intellij.openapi.diagnostic.Logger;
import com.intellij.openapi.editor.*;
import com.intellij.openapi.editor.colors.EditorFontType;
import com.intellij.openapi.editor.event.*;
import com.intellij.openapi.editor.markup.*;
import com.intellij.openapi.fileEditor.FileDocumentManager;
import com.intellij.openapi.project.DumbAware;
import com.intellij.openapi.project.DumbAwareAction;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.ui.popup.JBPopupFactory;
import com.intellij.openapi.util.Disposer;
import com.intellij.openapi.util.Key;
import com.intellij.openapi.vfs.VirtualFile;
import com.intellij.psi.PsiDocumentManager;
import com.intellij.ui.JBColor;
import com.intellij.util.Alarm;
import com.redhat.devtools.lsp4ij.LSPIJUtils;
import com.redhat.devtools.lsp4ij.LanguageServiceAccessor;
import org.eclipse.lsp4j.*;
import org.eclipse.lsp4j.services.TextDocumentService;

import javax.swing.*;
import java.awt.*;
import java.awt.event.WindowAdapter;
import java.awt.event.WindowEvent;
import com.intellij.openapi.project.ProjectManager;
import java.awt.event.HierarchyEvent;
import java.awt.event.HierarchyListener;
import java.net.URI;
import java.util.List;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;

public final class GoNavigation implements EditorFactoryListener {
    private static final Key<Session> KEY = Key.create("rs-gopls.navigation");
    private static final Logger LOG = Logger.getInstance(GoNavigation.class);

    @Override public void editorCreated(EditorFactoryEvent event) {
        Editor editor = event.getEditor();
        if (editor.getEditorKind() != EditorKind.MAIN_EDITOR || editor.getProject() == null) return;
        VirtualFile file = FileDocumentManager.getInstance().getFile(editor.getDocument());
        if (file == null || !file.isInLocalFileSystem() || !"go".equals(file.getExtension())) return;
        editor.putUserData(KEY, new Session(editor, file));
    }

    @Override public void editorReleased(EditorFactoryEvent event) {
        var editor = event.getEditor();
        var session = editor.getUserData(KEY);
        if (session != null) {
            editor.putUserData(KEY, null);
            Disposer.dispose(session);
        }
    }

    // 只在可见编辑器空闲时发起查询。先完成实现导航，再统计引用。
    private static final class Session implements Disposable, EditorMouseListener, EditorMouseMotionListener, HierarchyListener {
        final Editor editor;
        final Project project;
        final Document document;
        final TextDocumentIdentifier id;
        final Alarm alarm = new Alarm(this);
        Window window;
        final WindowAdapter focus = new WindowAdapter() {
            @Override public void windowGainedFocus(WindowEvent event) { schedule(250); }
        };
        final List<Site> sites = new ArrayList<>();
        TextDocumentService service;
        CompletableFuture<?> pending;
        boolean indexed, disposed;
        int retries;

        Session(Editor editor, VirtualFile file) {
            this.editor = editor;
            project = editor.getProject();
            document = editor.getDocument();
            id = new TextDocumentIdentifier(LSPIJUtils.toUriAsString(file));
            editor.addEditorMouseListener(this, this);
            editor.addEditorMouseMotionListener(this, this);
            editor.getContentComponent().addHierarchyListener(this);
            // 仅在 Go 编辑器中绑定实现跳转，其他语言的快捷键保持不变。
            new DumbAwareAction() {
                @Override public void actionPerformed(AnActionEvent event) {
                    int caret = editor.getCaretModel().getOffset();
                    for (Site site : sites) {
                        if (site.targets != null && !site.targets.isEmpty() && caret >= site.offset && caret <= site.end) {
                            site.open(site.targets, site.label());
                            return;
                        }
                    }
                    var manager = ActionManager.getInstance();
                    var action = manager.getAction("LSP.GotoImplementation");
                    if (action != null) manager.tryToExecute(action, event.getInputEvent(),
                            editor.getContentComponent(), event.getPlace(), true);
                }
            }.registerCustomShortcutSet(new CustomShortcutSet(KeyStroke.getKeyStroke("meta alt B")),
                    editor.getContentComponent(), this);
            editor.getScrollingModel().addVisibleAreaListener(e -> schedule(220), this);
            EditorFactory.getInstance().getEventMulticaster().addDocumentListener(new DocumentListener() {
                @Override public void documentChanged(DocumentEvent e) {
                    var changed = FileDocumentManager.getInstance().getFile(e.getDocument());
                    if (disposed || project.isDisposed() || changed == null || !"go".equals(changed.getExtension())) return;
                    if (e.getDocument() != document && !com.intellij.openapi.roots.ProjectFileIndex
                            .getInstance(project).isInContent(changed)) return;
                    SwingUtilities.invokeLater(() -> {
                        if (disposed) return;
                        clear();
                        schedule(800);
                    });
                }
            }, this);
            schedule(650);
        }

        @Override public void hierarchyChanged(HierarchyEvent event) {
            if ((event.getChangeFlags() & HierarchyEvent.SHOWING_CHANGED) == 0 || disposed) return;
            if (editor.getContentComponent().isShowing()) schedule(350);
            else cancel();
        }

        void cancel() {
            var old = pending;
            pending = null;
            if (old != null) old.cancel(true);
        }

        void clear() {
            cancel();
            if (editor instanceof EditorEx ex && !editor.isDisposed()) ex.setCustomCursor(this, null);
            sites.forEach(Site::remove);
            sites.clear();
            indexed = false;
            retries = 0;
        }

        @Override public void dispose() {
            disposed = true;
            editor.getContentComponent().removeHierarchyListener(this);
            if (window != null) window.removeWindowFocusListener(focus);
            clear();
        }

        void schedule(int delay) {
            if (disposed || project.isDisposed()) return;
            alarm.cancelAllRequests();
            alarm.addRequest(this::next, delay);
        }

        // 过期响应不写回编辑器，避免编辑或切换项目后误跳转。
        <T> void request(CompletableFuture<T> future, Consumer<T> accept) {
            long stamp = document.getModificationStamp();
            pending = future;
            future.whenCompleteAsync((result, error) -> {
                if (disposed || editor.isDisposed() || project.isDisposed() || pending != future) return;
                pending = null;
                if (document.getModificationStamp() != stamp) return;
                if (error != null) {
                    LOG.debug("Go navigation request failed", error);
                    if (++retries <= 2) schedule(1500);
                    return;
                }
                if (service == null && result instanceof List<?> list && list.isEmpty()) {
                    if (++retries <= 3) schedule(1200);
                    return;
                }
                retries = 0;
                accept.accept(result);
                schedule(45);
            }, SwingUtilities::invokeLater);
        }

        void next() {
            if (disposed || project.isDisposed() || editor.isDisposed() || pending != null
                    || !editor.getContentComponent().isShowing()) return;
            // 多项目恢复时只处理前台窗口，避免所有项目同时发起全局搜索。
            var current = SwingUtilities.getWindowAncestor(editor.getContentComponent());
            if (window != current) {
                if (window != null) window.removeWindowFocusListener(focus);
                window = current;
                if (window != null) window.addWindowFocusListener(focus);
            }
            if (window == null || (!window.isActive() && ProjectManager.getInstance().getOpenProjects().length > 1)) return;
            if (service == null) {
                var psi = PsiDocumentManager.getInstance(project).getPsiFile(document);
                if (psi == null) return;
                request(LanguageServiceAccessor.getInstance(project).getLanguageServers(psi,
                        f -> "local.rs-gopls".equals(f.getServerDefinition().getId()), f -> true), servers -> {
                    if (!servers.isEmpty()) service = servers.get(0).getTextDocumentService();
                });
                return;
            }
            if (!indexed) {
                request(service.documentSymbol(new DocumentSymbolParams(id)), symbols -> {
                    if (symbols != null) for (var entry : symbols) {
                        if (entry.isRight()) collect(entry.getRight(), false);
                        else {
                            var symbol = entry.getLeft();
                            add(symbol.getName(), symbol.getKind(), symbol.getLocation().getRange(), false);
                        }
                    }
                    indexed = true;
                });
                return;
            }
            var view = editor.getScrollingModel().getVisibleArea();
            if (view.isEmpty()) return;
            int first = editor.xyToLogicalPosition(new Point(0, view.y)).line;
            int last = editor.xyToLogicalPosition(new Point(0, view.y + view.height)).line;
            Site refs = null;
            for (var site : sites) {
                int line = site.pos.getLine();
                if (line < first || line > last || editor.getFoldingModel().isOffsetCollapsed(site.offset)) continue;
                if (site.targets == null) {
                    request(service.implementation(new ImplementationParams(id, site.pos)), result -> {
                        List<Location> hits = new ArrayList<>();
                        if (result != null) {
                            if (result.isLeft()) hits.addAll(result.getLeft());
                            else for (var link : result.getRight())
                                hits.add(new Location(link.getTargetUri(), link.getTargetSelectionRange()));
                        }
                        site.targets = hits;
                        site.render();
                    });
                    return;
                }
                if (refs == null && site.refs == null) refs = site;
            }
            if (refs != null) {
                var site = refs;
                request(service.references(new ReferenceParams(id, site.pos, new ReferenceContext(false))), hits -> {
                    site.refs = hits == null ? List.of() : hits;
                    site.render();
                });
            }
        }

        void collect(DocumentSymbol symbol, boolean inInterface) {
            if (!(inInterface && symbol.getKind() == SymbolKind.Interface))
                add(symbol.getName(), symbol.getKind(), symbol.getSelectionRange(), inInterface);
            if (symbol.getChildren() != null)
                for (var child : symbol.getChildren()) collect(child, symbol.getKind() == SymbolKind.Interface);
        }

        void add(String name, SymbolKind kind, Range range, boolean inInterface) {
            if (kind != SymbolKind.Interface && kind != SymbolKind.Method && kind != SymbolKind.Struct) return;
            Position pos = range.getStart();
            if (pos.getLine() >= document.getLineCount()) return;
            int offset = LSPIJUtils.toOffset(pos, document);
            String prefix = document.getCharsSequence().subSequence(document.getLineStartOffset(pos.getLine()), offset).toString();
            boolean forward = kind == SymbolKind.Interface || inInterface ||
                    (kind == SymbolKind.Method && !prefix.stripLeading().startsWith("func"));
            sites.add(new Site(name, pos, offset, LSPIJUtils.toOffset(range.getEnd(), document), forward));
        }

        @Override public void mouseMoved(EditorMouseEvent event) {
            if (!(editor instanceof EditorEx ex)) return;
            var item = event.getInlay();
            var bounds = item == null ? null : item.getBounds();
            boolean link = bounds != null && item.getRenderer() instanceof Site site
                    && event.getMouseEvent().getX() >= bounds.x + site.indent;
            ex.setCustomCursor(this, link ? Cursor.getPredefinedCursor(Cursor.HAND_CURSOR) : null);
        }

        @Override public void mouseExited(EditorMouseEvent event) {
            if (editor instanceof EditorEx ex) ex.setCustomCursor(this, null);
        }

        @Override public void mouseClicked(EditorMouseEvent e) {
            if (!SwingUtilities.isLeftMouseButton(e.getMouseEvent())) return;
            var inlay = e.getInlay();
            if (inlay == null || !(inlay.getRenderer() instanceof Site site)) return;
            var bounds = inlay.getBounds();
            if (bounds == null) return;
            int x = e.getMouseEvent().getX() - bounds.x - site.indent;
            if (x < 0 || x + site.indent >= bounds.width) return;
            if (x < site.split && !site.targets.isEmpty()) site.open(site.targets, site.label());
            else if (x >= site.split && site.refs != null) site.open(site.refs, "References");
            e.consume();
        }

        // 每个声明复用一份目标集合，点击时无需再次扫描工作区。
        final class Site implements EditorCustomElementRenderer {
            final String name;
            final Position pos;
            final int offset, end;
            final boolean forward;
            List<Location> targets;
            List<? extends Location> refs;
            RangeHighlighter marker;
            Inlay<Site> inlay;
            int indent, split;
            String left, right;

            Site(String name, Position pos, int offset, int end, boolean forward) {
                this.name = name;
                this.pos = pos;
                this.offset = offset;
                this.end = end;
                this.forward = forward;
            }

            String label() {
                return forward ? "Implementations" : "Interfaces";
            }

            void remove() {
                if (inlay != null) inlay.dispose();
                if (marker != null && marker.isValid()) editor.getMarkupModel().removeHighlighter(marker);
            }

            void render() {
                if (!targets.isEmpty() && marker == null) {
                    marker = editor.getMarkupModel().addLineHighlighter(pos.getLine(), HighlighterLayer.ADDITIONAL_SYNTAX, null);
                    marker.setGutterIconRenderer(new Arrow(this));
                }
                left = targets.isEmpty() ? "" : targets.size() + (forward ? " implementation" : " interface")
                        + (targets.size() == 1 ? "" : "s");
                right = refs == null || refs.isEmpty() ? "" : refs.size() + (refs.size() == 1 ? " reference" : " references");
                if (left.isEmpty() && right.isEmpty()) return;
                if (inlay == null) inlay = editor.getInlayModel().addBlockElement(offset, false, true, 0, this);
                else inlay.update();
            }

            Font font() {
                var scheme = editor.getColorsScheme();
                return scheme.getFont(EditorFontType.PLAIN).deriveFont(Math.max(10f, scheme.getEditorFontSize2D() - 2));
            }

            @Override public int calcWidthInPixels(Inlay element) {
                var fm = editor.getContentComponent().getFontMetrics(font());
                int start = document.getLineStartOffset(pos.getLine());
                while (start < offset && Character.isWhitespace(document.getCharsSequence().charAt(start))) start++;
                indent = editor.offsetToXY(start).x;
                split = left.isEmpty() ? 0 : fm.stringWidth(left + (right.isEmpty() ? "" : "   "));
                return Math.max(1, indent + split + fm.stringWidth(right));
            }

            @Override public void paint(Inlay element, Graphics g, Rectangle rect, TextAttributes attributes) {
                g.setFont(font());
                g.setColor(JBColor.GRAY);
                int y = rect.y + (rect.height + g.getFontMetrics().getAscent() - g.getFontMetrics().getDescent()) / 2;
                g.drawString(left, rect.x + indent, y);
                g.drawString(right, rect.x + indent + split, y);
            }

            void open(List<? extends Location> hits, String title) {
                if (hits.isEmpty() || disposed || !sites.contains(this)) return;
                if (hits.size() == 1) {
                    LSPIJUtils.openInEditor(hits.get(0), project);
                    return;
                }
                var choices = new LinkedHashMap<String, Location>();
                for (Location hit : hits) {
                    var at = hit.getRange().getStart();
                    String path = URI.create(hit.getUri()).getPath();
                    var root = project.getBasePath();
                    if (root != null && path.startsWith(root + "/")) path = path.substring(root.length() + 1);
                    choices.put(path + ":" + (at.getLine() + 1) + ":" + (at.getCharacter() + 1), hit);
                }
                var point = editor.offsetToXY(offset);
                point.y += editor.getLineHeight();
                JBPopupFactory.getInstance().createPopupChooserBuilder(List.copyOf(choices.keySet()))
                        .setTitle(title + " of " + name).setNamerForFiltering(s -> s)
                        .setItemChosenCallback(s -> LSPIJUtils.openInEditor(choices.get(s), project))
                        .createPopup().show(new RelativePoint(editor.getContentComponent(), point));
            }
        }
    }

    private static final class Arrow extends GutterIconRenderer implements DumbAware {
        final Session.Site site;
        Arrow(Session.Site site) { this.site = site; }
        @Override public Icon getIcon() { return site.forward ? AllIcons.Gutter.ImplementedMethod : AllIcons.Gutter.ImplementingMethod; }
        @Override public boolean isNavigateAction() { return true; }
        @Override public String getTooltipText() { return site.label() + " of " + site.name + " (" + site.targets.size() + ")"; }
        @Override public AnAction getClickAction() {
            return new DumbAwareAction() {
                @Override public void actionPerformed(AnActionEvent e) { site.open(site.targets, site.label()); }
            };
        }
        @Override public boolean equals(Object other) { return other instanceof Arrow a && site == a.site; }
        @Override public int hashCode() { return site.hashCode(); }
    }
}
