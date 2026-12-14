"""Go 1.25 stdlib and range-function regression over a real LSP connection."""
import argparse
import os
import tempfile
from pathlib import Path
from lsp_harness import LspClient, PausedGoList, executable, path_from_uri, position_at


def check(binary):
    root = Path(__file__).resolve().parent / "fixtures/go125"
    file = root / "main.go"
    source = file.read_text()
    doc = {"uri": file.as_uri()}
    # 暂停包图加载，确保接收者的直接成员可在冷启动时跳转。
    with tempfile.TemporaryDirectory() as directory:
        gate = PausedGoList(Path(directory), 30)
        env = {**os.environ, **gate.environment, "GOPROXY": "off", "GOWORK": "off"}
        client = LspClient([binary], root, 30, environment=env)
        try:
            with gate.pause():
                client.initialize()
                client.open_document(file, source)
                pos = position_at(source, source.index("return h.Entry") + len("return h."))
                request = client.start_request("textDocument/definition", textDocument=doc, position=pos)
                hit = client.wait_response(request, timeout=5)["result"]
                assert hit["range"]["start"] == position_at(source, source.index("Entry T")), hit
            client.shutdown()
        finally:
            client.close()
    client = LspClient([binary], root, 60)
    try:
        client.initialize()
        client.open_document(file, source)
        # 校验标准库方法、泛型别名和迭代变量的实际落点与补全内容。
        for token, filename in [
            ("wg.Go", "waitgroup.go"),
            ("reflect.TypeAssert", "value.go"),
            ("root.MkdirAll", "root.go"),
            ("x.Value.Name", "main.go"),
            ("u.Name", "main.go"),
            ("item.Name", "main.go"),
            ("candidate.Name", "main.go"),
            ("key.Name", "main.go"),
            ("val.Value.Name", "main.go"),
            ("direct.Name", "main.go"),
        ]:
            name = token.split(".")[-1]
            offset = source.index(token) + len(token) - len(name)
            params = dict(textDocument=doc, position=position_at(source, offset))
            hit = client.request("textDocument/definition", **params)
            assert hit and path_from_uri(hit["uri"]).name == filename, (token, hit)
            start = hit["range"]["start"]
            line = path_from_uri(hit["uri"]).read_text().splitlines()[start["line"]]
            assert line[start["character"]:].startswith(name), (token, hit)
            if filename == "main.go":
                assert start == position_at(source, source.index("Name string")), token
            response = client.request("textDocument/completion", **params)
            items = response if isinstance(response, list) else response["items"]
            assert name in [item["label"] for item in items], token
        # 同名局部变量必须绑定到自身的字段，不能误跳到外层接收者。
        pos = position_at(source, source.rindex("return h.Entry") + len("return h."))
        hit = client.request("textDocument/definition", textDocument=doc, position=pos)
        assert hit["range"]["start"] == position_at(source, source.index("Entry string")), hit
        diagnostics = client.request("textDocument/diagnostic", textDocument=doc)
        assert not diagnostics["items"], diagnostics
        # 连续未保存编辑不得返回已有版本的字段。
        for version in range(2, 22):
            field = f"Name{version}"
            updated = source.replace("Name", field)
            client.change_document(file, version, updated)
            pos = position_at(updated, updated.index("u." + field) + 2)
            result = client.request("textDocument/completion", textDocument=doc, position=pos)
            items = result if isinstance(result, list) else result["items"]
            assert [item["label"] for item in items] == [field], (version, items[:2])
        client.close_document(file)
        client.shutdown()
    finally:
        client.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=executable)
    check(parser.parse_args().server)
