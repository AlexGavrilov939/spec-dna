#!/usr/bin/env python3
"""Builds the documentation site and checks the links of the pages.

Usage:
    scripts/site.py links              check each relative link of the Markdown files
    scripts/site.py build [--out DIR]  build the site and check the links of its HTML

The Markdown pages stay the source, and GitHub shows them as they are. `build`
copies the pages of site/SUMMARY.md into DIR/src (default: target/site), with
the same relative paths. It changes only the links that the site cannot follow:
a link to a file that is no page of the site goes to that file on GitHub, and
`README.md` becomes `index.md`. Then mdBook ($MDBOOK, else `mdbook` on PATH)
writes DIR/book.

The script needs Python 3.9 or later and no package.
"""

import html.parser
import os
import posixpath
import re
import shutil
import subprocess
import sys
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO = "https://github.com/AlexGavrilov939/spec-dna"
BRANCH = "master"
ASSETS = (".png", ".svg", ".jpg", ".jpeg", ".gif", ".webp")
# The site makes this page: the folder of the decisions has no index page.
ADR_INDEX = "docs/adr/README.md"

SCHEME = re.compile(r"^[a-z][a-z0-9+.-]*:", re.I)
INLINE = re.compile(r"\]\((<[^>]*>|(?:[^()\s]|\([^()\s]*\))+)(?:\s+\"[^\"]*\")?\)")
DEFINITION = re.compile(r"^ {0,3}\[(?!\^)[^\]]+\]:\s+(\S+)")
ATTRIBUTE = re.compile(r"\b(?:src|srcset|href)=[\"']([^\"']*)[\"']")
FENCE = re.compile(r"^\s*(`{3,}|~{3,})")
HEADING = re.compile(r"^ {0,3}(#{1,6})\s+(.*?)(?:\s+#+)?\s*$")
CODE = re.compile(r"(`+)(?:(?!\1).)+?\1")
# A part of a page that GitHub shows and the site does not.
SKIP = re.compile(r"<!-- site: skip -->\n.*?<!-- site: end -->\n?", re.S)
PICTURE = re.compile(
    r'<picture>\s*(?:<source media="\(max-width: 600px\) and \(prefers-color-scheme: dark\)" srcset="([^"]+)">\s*'
    r'<source media="\(max-width: 600px\)" srcset="([^"]+)">\s*)?'
    r'<source media="\(prefers-color-scheme: dark\)" srcset="([^"]+)">\s*'
    r'<img alt="([^"]*)" src="([^"]+)"([^>]*)>\s*</picture>'
)
SEPARATOR = re.compile(r"^\s*\|?(?:\s*:?-+:?\s*\|)+\s*(?::?-+:?)?\s*$")
# A table with a longer cell than this is not readable as a table.
LONG_CELL = 30


def read(path):
    with open(os.path.join(ROOT, path), encoding="utf-8") as f:
        return f.read()


def prose(text):
    """Gives (number, line, masked) for each line outside a fenced block. In
    `masked`, each code span is blank, so a link in code is no link."""
    fence = None
    for number, line in enumerate(text.split("\n")):
        found = FENCE.match(line)
        if fence:
            if found and found.group(1).startswith(fence) and line.strip() == found.group(1):
                fence = None
            continue
        if found:
            fence = found.group(1)
            continue
        yield number, line, CODE.sub(lambda m: "x" * len(m.group(0)), line)


def targets(line, masked):
    """The spans of the link targets of a line, from left to right."""
    spans = []
    for pattern in (INLINE, DEFINITION, ATTRIBUTE):
        for m in pattern.finditer(masked):
            start, end = m.span(1)
            if line[start:end].startswith("<"):
                start, end = start + 1, end - 1
            spans.append((start, end))
    return sorted(set(spans))


def split(page, target):
    """The repository path and the fragment of a relative link, or None."""
    if SCHEME.match(target) or target.startswith(("#", "/")):
        return None
    path, _, fragment = target.partition("#")
    path = urllib.parse.unquote(path)
    joined = posixpath.normpath(posixpath.join(posixpath.dirname(page), path))
    return ("" if joined == "." else joined), fragment


def slugs(text):
    """The anchors that GitHub gives to the headings of a page."""
    seen = {}
    found = set()
    for _, line, _ in prose(text):
        m = HEADING.match(line)
        if not m:
            continue
        title = re.sub(r"\[([^\]]*)\](\([^)]*\)|\[[^\]]*\])?", r"\1", m.group(2))
        title = re.sub(r"<[^>`]*>(?![^`]*`)", "", title).replace("`", "")
        slug = "".join(c for c in title.lower() if c.isalnum() or c in " -_").replace(" ", "-")
        count = seen.get(slug, 0)
        seen[slug] = count + 1
        found.add(slug if count == 0 else f"{slug}-{count}")
    return found


def tracked():
    out = subprocess.run(
        ["git", "-C", ROOT, "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        check=True,
        capture_output=True,
    ).stdout.decode()
    files = {f for f in out.split("\0") if f and os.path.lexists(os.path.join(ROOT, f))}
    folders = {""}
    for f in files:
        while "/" in f:
            f = posixpath.dirname(f)
            folders.add(f)
    return files, folders


def check_links():
    """Each relative link of a Markdown file names a file or a folder of the
    repository, and its fragment is an anchor of that page."""
    files, folders = tracked()
    anchors = {}
    errors = []
    pages = sorted(
        f for f in files
        if f.endswith(".md") and not f.startswith(("tests/", "playground", "site/"))
    )
    for page in pages:
        for number, line, masked in prose(read(page)):
            for start, end in targets(line, masked):
                target = line[start:end]
                if SCHEME.match(target) or target.startswith("/"):
                    continue
                if target.startswith("#"):
                    path, fragment = page, target[1:]
                else:
                    path, fragment = split(page, target)
                where = f"{page}:{number + 1}: `{target}`"
                if path not in files and path not in folders:
                    errors.append(f"{where}: no file `{path}`")
                elif fragment and path.endswith(".md"):
                    if path not in anchors:
                        anchors[path] = slugs(read(path))
                    if urllib.parse.unquote(fragment) not in anchors[path]:
                        errors.append(f"{where}: no heading `#{fragment}` in `{path}`")
    return len(pages), errors


def title(page):
    for _, line, _ in prose(read(page)):
        m = HEADING.match(line)
        if m:
            return m.group(2).replace("[", "(").replace("]", ")")
    return page


def decisions():
    """The pages of the decisions, in the order of their numbers."""
    names = os.listdir(os.path.join(ROOT, "docs/adr"))
    return [f"docs/adr/{n}" for n in sorted(names) if n.endswith(".md") and n != "README.md"]


def summary():
    """site/SUMMARY.md and the pages that it names."""
    text = read("site/SUMMARY.md")
    return text, [m.group(1) for m in re.finditer(r"\]\(([^)]+)\)", text)]


def staged(page):
    """The path of a page in the source folder of mdBook."""
    if posixpath.basename(page) == "README.md":
        return posixpath.join(posixpath.dirname(page), "index.md")
    return page


def body_of(text):
    """The text of a page without its front matter, which the site would show."""
    if text.startswith("---\n"):
        end = text.find("\n---\n", 3)
        if end >= 0:
            return text[end + 5 :].lstrip("\n")
    return text


def themed(text):
    """`<picture>` follows the setting of the computer, and a reader of the site
    selects a theme. Thus the site gets 2 images, and the style sheet shows 1."""

    def both(m):
        narrow_dark, narrow_light, dark, alt, light, more = m.groups()
        # A width in pixels makes a small mark, such as the logo.
        kind = "mark" if re.search(r'width="\d+"', more) else "figure"
        images = []
        for theme, src, narrow in (("on-light", light, narrow_light), ("on-dark", dark, narrow_dark)):
            image = f'<img class="{theme}" alt="{alt}" src="{src}"{more}>'
            if narrow:
                image = f'<picture><source media="(max-width: 600px)" srcset="{narrow}">{image}</picture>'
            # A large figure opens in full size, for a narrow screen.
            images.append(image if kind == "mark" else f'<a href="{src}">{image}</a>')
        return "\n".join([f'<div class="{kind}">', *images, "</div>"])

    return PICTURE.sub(both, text)


def cells(line):
    line = line.strip().removeprefix("|")
    line = line[:-1] if line.endswith("|") and not line.endswith("\\|") else line
    return [c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", line)]


def record(header, body, row):
    """One row of a table: the first cell as a title line with the short cells,
    then the cell of the column `body` as a paragraph. Each other cell keeps the
    name of its column, so a row reads the same way as the next one."""
    title = row[0] if body else ""
    # A long first cell is not set in bold.
    head = f"**{title}**" if 0 < len(title.split()) <= 12 else title
    for i, value in enumerate(row):
        if i not in (0, body) and value:
            head += f" · {header[i]}: {value}"
    text = row[body]
    if text and len(header) > 2:
        text = f"*{header[body]}:* {text}"
    return ['<div class="record">', "", head, "", text, "", "</div>"]


def records(text):
    """Writes each table that has a long cell as records. GitHub keeps the table."""
    lines = text.split("\n")
    inside = {number for number, _, _ in prose(text)}
    out, i = [], 0
    while i < len(lines):
        table = (
            i in inside
            and lines[i].startswith("|")
            and i + 1 < len(lines)
            and SEPARATOR.match(lines[i + 1])
        )
        if not table:
            out.append(lines[i])
            i += 1
            continue
        end = i + 2
        # A row can omit its first pipe. A blank line ends the table.
        while end < len(lines) and lines[end].strip() and "|" in lines[end]:
            end += 1
        header = cells(lines[i])
        rows = [(cells(r) + [""] * len(header))[: len(header)] for r in lines[i + 2 : end]]
        if any(len(c.split()) > LONG_CELL for r in rows for c in r):
            # One column of text for the whole table: the longest after the first.
            columns = range(1, len(header)) or range(1)
            body = max(columns, key=lambda c: sum(len(r[c].split()) for r in rows))
            out.append("")
            for row in rows:
                out += record(header, body, row)
            out.append("")
        else:
            out += lines[i:end]
        i = end
    return "\n".join(out)


def rewrite(page, text, pages, assets, folders):
    """The text of a page with the links of the site."""
    lines = text.split("\n")
    for number, line, masked in prose(text):
        for start, end in reversed(targets(line, masked)):
            found = split(page, line[start:end])
            if found is None:
                continue
            path, fragment = found
            index = posixpath.join(path, "README.md")
            if path in folders and index in pages:
                path = index
            if path in pages:
                new = posixpath.relpath(staged(path), posixpath.dirname(staged(page)) or ".")
            elif path.lower().endswith(ASSETS):
                assets.add(path)
                continue
            else:
                kind = "tree" if path in folders else "blob"
                new = f"{REPO}/{kind}/{BRANCH}/{path}"
            # `split` decoded the path, and a space would end the link.
            new = new.replace(" ", "%20")
            if fragment:
                new += "#" + fragment
            line = line[:start] + new + line[end:]
        lines[number] = line
    return "\n".join(lines)


class Page(html.parser.HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
        self.links = []

    def handle_starttag(self, tag, attrs):
        for name, value in attrs:
            if value is None:
                continue
            if name in ("id", "name"):
                self.ids.add(value)
            elif name in ("href", "src", "srcset"):
                self.links.append(value)


def check_html(book):
    """Each relative link of the built site names a file and an anchor of it."""
    parsed = {}
    for folder, _, names in os.walk(book):
        for name in names:
            if name.endswith(".html") and name not in ("print.html", "404.html"):
                path = os.path.relpath(os.path.join(folder, name), book).replace(os.sep, "/")
                parser = Page()
                with open(os.path.join(book, path), encoding="utf-8") as f:
                    parser.feed(f.read())
                parsed[path] = parser
    errors = []
    for path, page in sorted(parsed.items()):
        for link in page.links:
            if SCHEME.match(link) or link.startswith("//"):
                continue
            file, _, fragment = link.partition("#")
            file = urllib.parse.unquote(file.partition("?")[0])
            if not file:
                target = path
            else:
                target = posixpath.normpath(posixpath.join(posixpath.dirname(path), file))
                if os.path.isdir(os.path.join(book, target)):
                    target = posixpath.normpath(posixpath.join(target, "index.html"))
            if not os.path.isfile(os.path.join(book, target)):
                errors.append(f"{path}: `{link}`: no file")
            elif fragment and target in parsed:
                if urllib.parse.unquote(fragment) not in parsed[target].ids:
                    errors.append(f"{path}: `{link}`: no anchor")
    return len(parsed), errors


def edit_links(book):
    """mdBook names the staged file in the link "edit this page". The link must
    name the file of the repository, and the page that the site makes has none."""
    for folder, _, names in os.walk(book):
        for name in names:
            if not name.endswith(".html"):
                continue
            path = os.path.join(folder, name)
            with open(path, encoding="utf-8") as f:
                text = f.read()

            def source(m):
                page = m.group(1)
                if page == posixpath.join(posixpath.dirname(ADR_INDEX), "index.md"):
                    return f"{REPO}/tree/{BRANCH}/{posixpath.dirname(ADR_INDEX)}"
                if posixpath.basename(page) == "index.md":
                    page = posixpath.join(posixpath.dirname(page), "README.md")
                return f"{REPO}/edit/{BRANCH}/{page}"

            new = re.sub(re.escape(f"{REPO}/edit/{BRANCH}/src/") + r"([^\"]+)", source, text)
            if new != text:
                with open(path, "w", encoding="utf-8") as f:
                    f.write(new)


def build(out):
    text, listed = summary()
    pages = set(listed)
    _, folders = tracked()
    src = os.path.join(out, "src")
    for old in (src, os.path.join(out, "book")):
        shutil.rmtree(old, ignore_errors=True)
    os.makedirs(src)
    assets = set()

    def write(path, content):
        full = os.path.join(src, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as f:
            f.write(content)

    for page in sorted(pages):
        if page == ADR_INDEX:
            body = "# Decisions\n\nThe architecture decision records (ADRs) of spec-dna.\n\n"
            body += "".join(
                f"- [{title(adr)}]({posixpath.basename(adr)})\n"
                for adr in decisions()
            )
        else:
            body = records(themed(SKIP.sub("", body_of(read(page)))))
            if page == "CHANGELOG.md":
                # The menu of the page lists the versions, not 100 times
                # "Added", "Changed" and "Fixed".
                body = re.sub(r"(?m)^### (.+)$", r"**\1**", body)
        write(staged(page), rewrite(page, body, pages, assets, folders))
    write("SUMMARY.md", re.sub(
        r"\]\(([^)]+)\)", lambda m: f"]({staged(m.group(1))})", text))
    for asset in sorted(assets):
        os.makedirs(os.path.dirname(os.path.join(src, asset)), exist_ok=True)
        shutil.copyfile(os.path.join(ROOT, asset), os.path.join(src, asset))
    for name in ("book.toml", "custom.css"):
        shutil.copyfile(os.path.join(ROOT, "site", name), os.path.join(out, name))
    shutil.copytree(os.path.join(ROOT, "site/theme"), os.path.join(out, "theme"), dirs_exist_ok=True)
    mdbook = os.environ.get("MDBOOK", "mdbook")
    book = os.path.join(out, "book")
    subprocess.run([mdbook, "build", out, "--dest-dir", book], check=True)
    edit_links(book)
    count, errors = check_html(book)
    if count < len(pages):
        errors.append(f"{book}: {count} HTML pages for {len(pages)} pages of SUMMARY.md")
    return count, errors


def main(args):
    if args[:1] == ["links"] and len(args) == 1:
        count, errors = check_links()
        what = "Markdown files"
    elif args[:1] == ["build"] and (len(args) == 1 or (len(args) == 3 and args[1] == "--out")):
        out = os.path.abspath(args[2]) if len(args) == 3 else os.path.join(ROOT, "target/site")
        count, errors = build(out)
        what = "HTML pages"
    else:
        print(__doc__, file=sys.stderr)
        return 2
    for error in errors:
        print(error, file=sys.stderr)
    print(f"site: {count} {what}, {len(errors)} broken links")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
