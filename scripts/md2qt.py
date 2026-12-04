"""A small Markdown → Qt rich-text (HTML 4 subset) converter for the docs embedded in the view.
Covers what docs/GUIDE.md and docs/RULES.md use: headings, paragraphs, lists (two levels,
ordered and not), tables, bold/italic/code, links and rules. Colours follow the view's palette."""
import html, re

PAL = {"text": "#e8ffe8", "dim": "#6f8a78", "faint": "#24302a", "green": "#39ff14",
       "cyan": "#00e5ff", "amber": "#ffb300", "panel2": "#0b0f12"}


NUM = re.compile(r"(?<![\w#/.])((?:[+\u2212\-\u00d7\u00f7~]\s?)?\d[\d,.]*(?:\s?%)?(?:\s?[\u00d7\u00f7/]\s?\d[\d,.]*)*)(?![\w])")
OPS = re.compile(r"\s([\u00d7\u00f7\u2212=])\s")


def inline(t):
    """Escape, then mark numbers and arithmetic (+20, ÷ 3, ×2, 450, 15%) like code, then the rest.
    Markers \x01…\x02 keep the later passes off the numbers; they become spans at the end."""
    t = html.escape(t, quote=False)
    codes = []
    t = re.sub(r"`([^`]+)`", lambda m: codes.append(m.group(1)) or f"\x03{chr(0xE000 + len(codes) - 1)}\x03", t)
    links = []
    t = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", lambda m: links.append(m.group(2)) or f"[{m.group(1)}](\x04{chr(0xE000 + len(links) - 1)}\x04)", t)
    t = NUM.sub(lambda m: f"\x01{m.group(1)}\x02", t)
    t = OPS.sub(lambda m: f" \x01{m.group(1)}\x02 ", t)
    t = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", lambda m: f'<a href="{m.group(2)}" style="color:{PAL["cyan"]}">{m.group(1)}</a>', t)
    t = re.sub(r"\*\*(.+?)\*\*", lambda m: f'<b style="color:{PAL["green"]}">{m.group(1)}</b>', t)
    t = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<i>\1</i>", t)
    t = re.sub("\x04(.)\x04", lambda m: links[ord(m.group(1)) - 0xE000], t)
    t = t.replace("\x01", f'<span style="color:{PAL["amber"]}; background-color:{PAL["panel2"]}">').replace("\x02", "</span>")
    t = re.sub("\x03(.)\x03", lambda m: f'<code style="color:{PAL["amber"]}; background-color:{PAL["panel2"]}">&nbsp;{codes[ord(m.group(1)) - 0xE000]}&nbsp;</code>', t)
    return t


def convert(md):
    out, para, lists, table = [], [], [], []

    def flush_para():
        if para:
            out.append(f'<p style="margin-top:4px; margin-bottom:8px">{inline(" ".join(para))}</p>')
            para.clear()

    def close_lists(depth=0):
        while len(lists) > depth:
            out.append(f"</li></{lists.pop()}>")

    def flush_table():
        if not table:
            return
        rows = [r for r in table if not re.match(r"^\|[\s:|-]+\|$", r)]
        cells = [[c.strip() for c in r.strip().strip("|").split("|")] for r in rows]
        h = "".join(f'<th align="left" style="color:{PAL["cyan"]}">{inline(c)}</th>' for c in cells[0])
        body = "".join("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in r) + "</tr>" for r in cells[1:])
        out.append(f'<table border="1" cellspacing="0" cellpadding="5" width="100%" '
                   f'style="border-color:{PAL["faint"]}; margin-bottom:10px"><tr>{h}</tr>{body}</table>')
        table.clear()

    # Join continuation lines (indented, after a list item) first, so inline markup that wraps
    # across source lines (**bold** over a line break) is converted whole.
    lines = []
    for raw in md.splitlines():
        if lines and raw.startswith("  ") and not raw.lstrip().startswith("|") and not re.match(r"^ *([-*]|\d+\.) ", raw) and lines[-1].strip() \
                and re.match(r"^ *([-*]|\d+\.) ", lines[-1]):
            lines[-1] = lines[-1].rstrip() + " " + raw.strip()
        else:
            lines.append(raw)
    for raw in lines:
        line = raw.rstrip()
        if line.lstrip().startswith("|"):
            flush_para(); close_lists()
            table.append(line.strip()); continue
        flush_table()
        if not line.strip():
            flush_para(); continue
        m = re.match(r"^(#{1,4}) (.*)", line)
        if m:
            flush_para(); close_lists()
            n = len(m.group(1))
            size, col, top = {1: (20, PAL["green"], 4), 2: (16, PAL["cyan"], 18), 3: (14, PAL["amber"], 12), 4: (13, PAL["amber"], 10)}[n]
            out.append(f'<p style="margin-top:{top}px; margin-bottom:6px; font-size:{size}px; color:{col}"><b>{inline(m.group(2))}</b></p>')
            continue
        if re.match(r"^-{3,}$", line):
            flush_para(); close_lists()
            out.append(f'<hr style="color:{PAL["faint"]}"/>'); continue
        m = re.match(r"^( *)([-*]|\d+\.) (.*)", line)
        if m and (not para or lists):
            flush_para()
            depth = len(m.group(1)) // 2 + 1
            kind = "ol" if m.group(2)[0].isdigit() else "ul"
            if len(lists) > depth:
                close_lists(depth)
            if len(lists) == depth:
                out.append("</li>")
            while len(lists) < depth:
                lists.append(kind)
                out.append(f'<{kind} style="margin-top:2px; margin-bottom:6px; -qt-list-indent:1">')
            out.append(f'<li style="margin-bottom:4px">{inline(m.group(3))}')
            continue
        close_lists()
        para.append(line.strip())
    flush_para(); flush_table(); close_lists()
    return f'<div style="color:{PAL["text"]}">' + "\n".join(out) + "</div>"


def sections(md):
    """Split a document at its level-2 headings: [{"title", "html"}]. The text before the first
    one (the title and introduction) is the first section, titled by the document's heading."""
    parts, cur, title = [], [], None
    for line in md.splitlines():
        if line.startswith("## "):
            if cur and any(l.strip() for l in cur):
                parts.append((title, cur))
            title, cur = line[3:].strip(), [line]
        else:
            cur.append(line)
    if cur:
        parts.append((title, cur))
    out = []
    for i, (t, lines) in enumerate(parts):
        if t is None:
            h1 = next((l[2:].strip() for l in lines if l.startswith("# ")), "Introduction")
            t = "Introduction" if " — " in h1 or len(h1) > 28 else h1
        out.append({"title": re.sub(r"\*\*|`", "", t), "html": convert("\n".join(lines))})
    return out
