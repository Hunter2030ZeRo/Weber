"""Build the bilingual, file://-compatible Weber guide from paired Markdown files."""
from pathlib import Path
from html import escape
import json
import re
from shutil import copyfile
from string import Template
import sys

from markdown_it import MarkdownIt
from pygments import highlight
from pygments.formatters import HtmlFormatter
from pygments.lexers import get_lexer_by_name

ROOT = Path(__file__).resolve().parent
SITE = ROOT / "site"
OUT = ROOT / "dist"
sys.path.insert(0, str(SITE))
from icons import icons

REV = "86e35455de2767f9068004d28dd0aca103e5e0a8"
REPO = "https://github.com/Hunter2030ZeRo/Weber"
SDK = json.loads((ROOT.parents[1] / "sdk/package.json").read_text())
GROUPS = [
    ("book", "시작하기", "Getting started", [
        ("index", "빠른 시작", "Quick start", "scripts/bootstrap.sh"),
        ("first-app", "첫 번째 앱", "Your first app", "examples/dom/src/main.ts"),
        ("project", "프로젝트 구조", "Project structure", "sdk/project.mjs"),
        ("troubleshooting", "문제 해결", "Troubleshooting", "sdk/diagnostics.mjs")]),
    ("box", "앱 개발", "Developing apps", [
        ("editor", "저장과 창 닫기", "Saving before close", "sdk/files.ts"),
        ("frameworks", "프레임워크와 Vite", "Frameworks and Vite", "sdk/vite.mjs"),
        ("bun", "Bun 백엔드", "Bun backend", "sdk/backend-runner.mjs"),
        ("native", "네이티브 백엔드", "Native backend", "sdk/backend-build.mjs"),
        ("distribution", "패키징과 배포", "Packaging and distribution", "sdk/build.mjs")]),
    ("code", "API 레퍼런스", "API reference", [
        ("api", "API 한눈에 보기", "API overview", "sdk/package.json"),
        ("runtime", "앱 시작과 수명 주기", "App lifecycle", "sdk/runtime.ts"),
        ("window", "창 관리", "Windows", "sdk/window.ts"),
        ("storage", "앱 저장소", "Storage", "sdk/storage.ts"),
        ("clipboard", "클립보드", "Clipboard", "sdk/clipboard.ts"),
        ("files", "텍스트 파일", "Text files", "sdk/files.ts"),
        ("system", "시스템과 알림", "System and notifications", "sdk/system.ts"),
        ("backend", "백엔드 호출", "Backend calls", "sdk/backend.ts"),
        ("hyprland", "Hyprland와 패널", "Hyprland and panels", "sdk/hyprland.mjs")]),
    ("spec", "개발 명세", "Specifications", [
        ("architecture", "실행 구조", "Runtime architecture", "src/main.rs"),
        ("cli", "CLI 명령어", "CLI commands", "sdk/cli.mjs"),
        ("config", "설정과 매니페스트", "Configuration and manifests", "sdk/project.mjs"),
        ("ipc", "IPC 프로토콜", "IPC protocol", "src/backend.rs"),
        ("testing", "테스트와 호환성", "Testing and compatibility", "src/host.rs")])
]
PAGES = {p[0]: p for *_, pages in GROUPS for p in pages}
LAYOUT = Template((SITE / "layout.html").read_text())
MD = MarkdownIt("commonmark", {"html": False}).enable("table")
LANGUAGES = {"ts": "TypeScript", "tsx": "TSX", "js": "JavaScript", "mjs": "JavaScript",
             "sh": "Shell", "bash": "Bash", "json": "JSON", "text": "Text",
             "rust": "Rust", "html": "HTML", "css": "CSS", "toml": "TOML"}


def parse(lang, name):
    path = ROOT / lang / (name + ".md")
    tokens = MD.parse(path.read_text())
    if tokens[0].tag != "h1" or tokens[3].type != "paragraph_open":
        raise ValueError(f"Expected a title and lead in {path}")
    return tokens


def headings(tokens):
    return [(t.tag, tokens[i + 1].content.replace(chr(96), ""))
            for i, t in enumerate(tokens) if t.type == "heading_open"]


def anchors(tokens):
    used = set()
    for tag, title in headings(tokens):
        key = "top" if tag == "h1" else re.sub("[^a-z0-9]+", "-", title.lower()).strip("-")
        if not key or key in used:
            raise ValueError(f"Use a unique English heading: {title}")
        used.add(key)
        yield key


def block(token, ko):
    lang = token.info.strip() or "text"
    lexer = get_lexer_by_name({"mjs": "js", "tsx": "ts", "jsonl": "json"}.get(lang, lang))
    code = highlight(token.content, lexer, HtmlFormatter(nowrap=True)).rstrip("\n")
    label = "코드 복사" if ko else "Copy code"
    lines = "\n".join(map(str, range(1, len(token.content.splitlines()) + 1)))
    return (f'<figure><figcaption>{icons["terminal"]}{escape(LANGUAGES.get(lang, lang))}'
            f'<button type="button" aria-label="{label}" title="{label}">{icons["copy"]}</button>'
            f'</figcaption><pre><span aria-hidden="true">{lines}</span><code>{code}</code></pre></figure>')


def render(tokens, keys, slug, search, ko):
    outline = []
    keys = iter(keys)
    for i, token in enumerate(tokens):
        if token.type == "heading_open":
            key = next(keys)
            token.attrSet("id", key)
            title = tokens[i + 1].content.replace(chr(96), "")
            if token.tag != "h3":
                outline.append(f'<a href="#{key}">{escape(title)}</a>')
            search.append([slug, key, tokens[1].content, title, ""])
        if token.type == "inline" and tokens[i - 1].type != "heading_open":
            search[-1][-1] += " " + "".join(c.content for c in token.children)
        if token.type == "fence":
            search[-1][-1] += " " + token.content
        for child in token.children or []:
            if child.type == "link_open":
                href = child.attrGet("href")
                if href.startswith("https://"):
                    continue
                if not href.endswith(".md") or href[:-3] not in PAGES:
                    raise ValueError(f"{slug}: invalid local link {href}")
                child.attrSet("href", href[:-3] + ".html")
        if token.type == "fence":
            token.content = block(token, ko)
            token.type = "html_block"
    article = MD.renderer.render(tokens, MD.options, {})
    article = article.replace("<table>", '<div class="table" tabindex="0"><table>').replace("</table>", "</table></div>")
    article = article.replace("<blockquote>", '<blockquote>' + icons["info"] + "<div>").replace("</blockquote>", "</div></blockquote>")
    return article, "".join(outline)


def build_page(lang, slug, tokens, keys, search):
    ko = lang == "ko"
    col = 1 if ko else 2
    pick = lambda a, b: a if ko else b
    active = ' aria-current="page"'
    sidebar, tabs = "", ""
    order = list(PAGES)
    for i, group in enumerate(GROUPS):
        rows = group[3]
        links = "".join(f'<a href="{p[0]}.html"{active if p[0] == slug else ""}>{p[col]}</a>' for p in rows)
        sidebar += (f'<details open><summary>{icons[group[0]]}{group[col]}{icons["down"]}</summary>'
                    f'{links}</details>')
        if PAGES[slug] in rows:
            label = group[col]
            tab = max(1, i)
    for i, (target, title) in enumerate([("index", pick("가이드", "Guides")), ("api", "API"),
                                         ("architecture", pick("개발 명세", "Specifications"))], 1):
        tabs += f'<a href="{target}.html"{active if tab == i else ""}>{title}</a>'
    pos = order.index(slug)
    neighbors = ""
    for idx, desc, side in [(pos - 1, pick("← 이전", "← Previous"), "prev"),
                            (pos + 1, pick("다음 →", "Next →"), "next")]:
        if 0 <= idx < len(order):
            name = order[idx]
            neighbors += f'<a rel="{side}" href="{name}.html">{desc}<b>{PAGES[name][col]}</b></a>'
    article, outline = render(tokens, keys, slug, search, ko)
    lead = "".join(c.content for c in tokens[4].children)
    return LAYOUT.substitute(
        icons, lang=lang, slug=slug, title=escape(tokens[1].content), lead=escape(lead),
        other=pick("en", "ko"), skip=pick("본문으로", "Skip to content"),
        menu=pick("문서 메뉴", "Documentation menu"), tabs=tabs, search=pick("문서 검색", "Search docs"),
        language=pick("언어 선택", "Language"), langname=pick("한국어", "English"),
        theme=pick("테마 변경", "Toggle theme"), repo=REPO, sidebar=sidebar, group=label,
        short=PAGES[slug][col], article=article, more=pick("문서 이동", "Further reading"),
        neighbors=neighbors, version=SDK["version"], revision=REV, shortrev=REV[:7],
        onpage=pick("이 페이지에서", "On this page"), outline=outline, source=PAGES[slug][3],
        view=pick("GitHub에서 소스 보기", "View source on GitHub"),
        placeholder=pick("함수명이나 키워드로 검색", "Search functions or keywords"),
        close=pick("닫기", "Close"))


def documented_exports():
    """Check the named declarations and aliases used by these SDK entry points."""
    aliases = {"solid": "runtime", "dev": "frameworks", "vite": "frameworks", "init": "cli"}
    symbols = {}
    for path, entry in SDK["exports"].items():
        name = path.removeprefix("./")
        page = aliases.get(name, name)
        paths = entry.values() if isinstance(entry, dict) else [entry]
        code = "\n".join((ROOT.parents[1] / "sdk" / p).read_text() for p in paths)
        public = set(re.findall(r"^export (?:async )?(?:function|interface|type|const) (\w+)", code, re.M))
        public.update(re.findall(r"^export \{ \w+ as (\w+) \}", code, re.M))
        if page not in PAGES or not public:
            raise ValueError(f"Check SDK export {path}")
        for lang in ("ko", "en"):
            doc = (ROOT / lang / f"{page}.md").read_text()
            for symbol in public:
                if not re.search(rf"(?<![A-Za-z0-9_$]){symbol}(?![A-Za-z0-9_$])", doc):
                    raise ValueError(f"Missing {symbol} in {lang}/{page}.md")
                symbols[symbol.lower()] = page
    return symbols


def main():
    symbols = documented_exports()
    print(f'{len(SDK["exports"])} SDK entry points, {len(symbols)} named exports')
    pages = {lang: {slug: parse(lang, slug) for slug in PAGES} for lang in ("ko", "en")}
    for slug in PAGES:
        ko, en = (docs[slug] for docs in pages.values())
        structural = {"heading_open", "table_open", "tr_open", "td_open", "th_open"}
        if [t.tag for t in ko if t.type in structural] != [t.tag for t in en if t.type in structural]:
            raise ValueError(f"Heading or table mismatch: {slug}")
        if [(t.info, t.content) for t in ko if t.type == "fence"] != [(t.info, t.content) for t in en if t.type == "fence"]:
            raise ValueError(f"Example mismatch: {slug}")
        for token in en:
            if token.type == "fence" and token.info in ("json", "jsonl"):
                for data in token.content.splitlines() if token.info == "jsonl" else [token.content]:
                    json.loads(data)
        if not (ROOT.parents[1] / PAGES[slug][3]).is_file():
            raise ValueError(f"Missing reference source: {slug}")
    for lang, docs in pages.items():
        dest = OUT / lang
        dest.mkdir(parents=True, exist_ok=True)
        search = []
        for slug, tokens in docs.items():
            html = build_page(lang, slug, tokens, anchors(pages["en"][slug]), search)
            (dest / f"{slug}.html").write_text(html)
        (dest / "search.js").write_text("window.weberIndex = " + json.dumps(search, ensure_ascii=False)
            + ";\nwindow.weberSymbols = " + json.dumps(symbols, sort_keys=True) + ";")
        print(f"{lang}: {len(docs)} pages, {len(search)} searchable sections")
    for asset in ("site.css", "site.js"):
        copyfile(SITE / asset, OUT / asset)
    (OUT / "index.html").write_text('<!doctype html><meta charset="utf-8"><title>Weber Docs</title>'
        '<meta http-equiv="refresh" content="0; url=ko/index.html">'
        '<a href="ko/index.html">한국어</a> · <a href="en/index.html">English</a>')


if __name__ == "__main__":
    main()
