#!/usr/bin/env python3
"""Make the animated pictures of the README: docs/media/desktop.svg and docs/media/update.svg.

    python3 docs/media/make_promo.py

They are drawings of the real desktop (its wallpaper, colours and texts) and of the real
output of veylctl, animated with CSS so that GitHub shows them moving.
"""
import base64
import html
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
VERSION = next(
    line.split('"')[1]
    for line in (ROOT / "Cargo.toml").read_text().splitlines()
    if line.startswith("version")
)

# Colours of the dark theme, see shell/services/Tokens.qml.
TEXT, TEXT2, TEXT3 = "#EDF5FA", "#B3C3D1", "#8FA3B5"
ACCENT, INK, SUCCESS, WARNING = "#9DD9F3", "#102A3A", "#84DBC0", "#F2CB91"
SURFACE = "#10253A"
FONT = "Inter, 'Segoe UI', system-ui, -apple-system, sans-serif"
MONO = "'JetBrains Mono', 'Cascadia Code', 'SF Mono', Menlo, Consolas, monospace"


def esc(text):
    return html.escape(text, quote=True)


def keyframes(name, cycle, points):
    """CSS keyframes from (second, declarations) pairs within one cycle."""
    body = " ".join(f"{100 * t / cycle:.2f}% {{{decl}}}" for t, decl in points)
    return f"@keyframes {name} {{{body}}}"


def show(name, cycle, start, end=None, fade=0.35):
    """Visible from start until end (or the end of the cycle)."""
    end = cycle - 0.4 if end is None else end
    return keyframes(name, cycle, [
        (0, "opacity:0"), (start, "opacity:0"), (start + fade, "opacity:1"),
        (end, "opacity:1"), (min(end + fade, cycle), "opacity:0"), (cycle, "opacity:0"),
    ])


# ---------------------------------------------------------------- the desktop

def desktop():
    w, h, cycle = 1280, 760, 20.0
    wallpaper = base64.b64encode((ROOT / "shell/assets/wallpaper-dark.jpg").read_bytes()).decode()
    css = [
        f"text {{ font-family: {FONT}; }}",
        f".mono {{ font-family: {MONO}; }}",
        ".glass { fill: rgba(16,37,58,0.72); stroke: rgba(212,240,250,0.16); stroke-width: 1; }",
        ".raised { fill: rgba(217,240,255,0.07); }",
        # The terminal window: floats, then is dragged to the left half.
        keyframes("snap", cycle, [
            (0, "transform: translate(300px,150px) scale(0.62)"),
            (1.2, "transform: translate(300px,150px) scale(0.62)"),
            (2.4, "transform: translate(120px,110px) scale(0.62)"),
            (3.0, "transform: translate(0px,0px) scale(1)"),
            (cycle, "transform: translate(0px,0px) scale(1)"),
        ]),
        show("hint", cycle, 1.9, 3.0, 0.2),
        show("chat", cycle, 3.4),
        show("msg1", cycle, 4.0),
        show("think", cycle, 4.8, 6.6, 0.2),
        show("msg2", cycle, 6.6),
        show("card", cycle, 8.0),
        keyframes("approve", cycle, [
            (0, f"fill:{ACCENT}"), (9.6, f"fill:{ACCENT}"), (9.8, f"fill:{SUCCESS}"),
            (cycle, f"fill:{SUCCESS}"),
        ]),
        show("done", cycle, 9.8),
        show("island", cycle, 4.8, 9.8, 0.3),
        keyframes("bar", cycle, [
            (0, "transform: scaleX(0)"), (4.8, "transform: scaleX(0)"),
            (9.6, "transform: scaleX(1)"), (cycle, "transform: scaleX(1)"),
        ]),
        show("clip", cycle, 11.2, 14.4),
        show("pick", cycle, 12.6, 14.4, 0.15),
        show("hover", cycle, 15.2, 18.6),
        keyframes("lift", cycle, [
            (0, "transform: translateY(0)"), (15.0, "transform: translateY(0)"),
            (15.3, "transform: translateY(-6px)"), (18.6, "transform: translateY(-6px)"),
            (18.9, "transform: translateY(0)"), (cycle, "transform: translateY(0)"),
        ]),
        keyframes("pulse", 2.0, [(0, "opacity:0.35"), (1.0, "opacity:1"), (2.0, "opacity:0.35")]),
        keyframes("cursor", 1.0, [(0, "opacity:1"), (0.5, "opacity:1"), (0.51, "opacity:0"), (1.0, "opacity:0")]),
    ]
    anim = lambda name, extra="": f'style="animation: {name} {cycle}s linear infinite;{extra}"'

    glyphs = {
        "terminal": '<path d="M-9 -6 l6 6 l-6 6 M1 7 h9" fill="none" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>',
        "browser": '<circle r="10" fill="none" stroke-width="2.2"/><path d="M-10 0 h20 M0 -10 c-6 6 -6 14 0 20 c6 -6 6 -14 0 -20" fill="none" stroke-width="1.8"/>',
        "files": '<path d="M-11 -7 h7 l3 3 h12 v12 h-22 z" fill="none" stroke-width="2.2" stroke-linejoin="round"/>',
        "notes": '<rect x="-9" y="-11" width="18" height="22" rx="3" fill="none" stroke-width="2.2"/><path d="M-5 -4 h10 M-5 1 h10 M-5 6 h6" stroke-width="2" stroke-linecap="round"/>',
        "chat": '<path d="M-11 -8 h22 v13 h-12 l-6 5 v-5 h-4 z" fill="none" stroke-width="2.2" stroke-linejoin="round"/>',
        "settings": '<circle r="4" fill="none" stroke-width="2.2"/><circle r="10" fill="none" stroke-width="2.2" stroke-dasharray="4 3.85"/>',
        "trash": '<path d="M-9 -7 h18 M-4 -7 v-3 h8 v3 M-7 -7 l1.5 17 h11 l1.5 -17" fill="none" stroke-width="2.2" stroke-linejoin="round"/>',
    }

    def dock_icon(x, color, glyph, name=None):
        a = anim("lift") if name else ""
        return (f'<g {a}><rect x="{x}" y="688" width="44" height="44" rx="12" fill="{color}"/>'
                f'<g transform="translate({x + 22} 710)" stroke="{INK}" fill="{INK}">{glyphs[glyph]}</g></g>')

    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" '
        f'role="img" aria-label="Veyl OS desktop, animated" fill="{TEXT}">',
        f"<style>{' '.join(css)}</style>",
        '<defs><clipPath id="screen"><rect width="1280" height="760" rx="18"/></clipPath>'
        '<filter id="shadow" x="-10%" y="-10%" width="120%" height="130%">'
        '<feDropShadow dx="0" dy="12" stdDeviation="16" flood-color="#000" flood-opacity="0.45"/></filter></defs>',
        '<g clip-path="url(#screen)">',
        f'<image href="data:image/jpeg;base64,{wallpaper}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid slice"/>',
        # Top bar.
        '<rect x="12" y="10" width="1256" height="38" rx="19" class="glass"/>',
        f'<text x="36" y="35" font-size="15" font-weight="600">Veyl</text>',
        f'<text x="92" y="35" font-size="14" fill="{TEXT2}">1  2  3</text>',
        f'<rect x="88" y="21" width="18" height="18" rx="6" fill="{ACCENT}" opacity="0.25"/>',
        # The island: a running agent task, with a stop button.
        f'<g {anim("island")}><rect x="470" y="14" width="340" height="30" rx="15" fill="rgba(8,20,32,0.85)"/>'
        f'<circle cx="490" cy="29" r="5" fill="{ACCENT}" style="animation: pulse 2s ease-in-out infinite"/>'
        f'<text x="504" y="34" font-size="13">Claude · editing README.md</text>'
        f'<rect x="700" y="26" width="70" height="5" rx="2.5" fill="rgba(255,255,255,0.12)"/>'
        f'<rect x="700" y="26" width="70" height="5" rx="2.5" fill="{ACCENT}" '
        f'style="transform-origin: 700px 0; animation: bar {cycle}s linear infinite"/>'
        f'<rect x="780" y="21" width="16" height="16" rx="5" fill="rgba(255,169,171,0.25)"/>'
        f'<rect x="785" y="26" width="6" height="6" rx="1" fill="#FFA9AB"/></g>',
        f'<text x="1056" y="35" font-size="13" fill="{TEXT2}">EN</text>',
        f'<g stroke="{TEXT2}" fill="none" stroke-width="1.8" stroke-linecap="round">'
        f'<path d="M1097 26 q10 -8 20 0 M1101 30 q6 -5 12 0"/><circle cx="1107" cy="34" r="1.2" fill="{TEXT2}"/>'
        f'<rect x="1130" y="23" width="22" height="12" rx="3"/><rect x="1133" y="26" width="13" height="6" rx="1" fill="{TEXT2}" stroke="none"/>'
        f'<path d="M1154 27 v4"/></g>',
        f'<text x="1244" y="35" font-size="14" font-weight="600" text-anchor="end">14:52</text>',
        # Terminal window, dragged to the left half.
        f'<g {anim("snap")} filter="url(#shadow)">',
        '<rect x="12" y="58" width="624" height="612" rx="14" class="glass"/>',
        f'<text x="324" y="84" font-size="13" text-anchor="middle" fill="{TEXT2}">Terminal</text>',
        '<circle cx="34" cy="80" r="6" fill="rgba(255,255,255,0.18)"/><circle cx="54" cy="80" r="6" fill="rgba(255,255,255,0.18)"/>',
        f'<text x="32" y="124" font-size="14" class="mono" fill="{SUCCESS}">~/projects/site</text>',
        f'<text x="32" y="148" font-size="14" class="mono">$ veylctl status</text>',
        f'<text x="32" y="172" font-size="14" class="mono" fill="{TEXT2}">Veyl {VERSION}</text>',
        f'<text x="32" y="196" font-size="14" class="mono" fill="{TEXT2}">Unfinished runs: 0</text>',
        f'<text x="32" y="232" font-size="14" class="mono">$ veylctl update --check</text>',
        f'<text x="32" y="256" font-size="14" class="mono" fill="{TEXT2}">Veyl is up to date.</text>',
        f'<text x="32" y="292" font-size="14" class="mono">$ <tspan style="animation: cursor 1s step-end infinite">▌</tspan></text>',
        "</g>",
        f'<g {anim("hint")}><rect x="12" y="58" width="624" height="612" rx="14" fill="{ACCENT}" opacity="0.10" '
        f'stroke="{ACCENT}" stroke-opacity="0.6" stroke-dasharray="8 6"/></g>',
        # The chat with an agent on the right half.
        f'<g {anim("chat")} filter="url(#shadow)">',
        '<rect x="644" y="58" width="624" height="612" rx="14" class="glass"/>',
        f'<text x="668" y="88" font-size="15" font-weight="600">Chat · Claude Code</text>',
        f'<rect x="1120" y="70" width="128" height="26" rx="13" class="raised"/>',
        f'<text x="1184" y="88" font-size="12" text-anchor="middle" fill="{TEXT2}">Auto · <tspan fill="{ACCENT}" font-weight="600">Ask</tspan> · Strict</text>',
        f'<g {anim("msg1")}><rect x="864" y="118" width="384" height="58" rx="16" fill="{ACCENT}"/>'
        f'<text x="884" y="143" font-size="14" fill="{INK}">Make the README of my site nicer,</text>'
        f'<text x="884" y="163" font-size="14" fill="{INK}">with a screenshot and install steps.</text></g>',
        f'<g {anim("think")}><text x="668" y="210" font-size="14" fill="{TEXT3}">Reading the project…</text></g>',
        f'<g {anim("msg2")}><rect x="664" y="192" width="420" height="80" rx="16" class="raised"/>'
        f'<text x="684" y="218" font-size="14">I rewrote the intro, added a screenshot</text>'
        f'<text x="684" y="238" font-size="14">and a short install section. One change</text>'
        f'<text x="684" y="258" font-size="14">needs your OK:</text></g>',
        f'<g {anim("card")}><rect x="664" y="288" width="584" height="132" rx="16" fill="rgba(217,240,255,0.06)" '
        f'stroke="rgba(204,235,255,0.2)"/>'
        f'<text x="688" y="318" font-size="14" font-weight="600">Edit README.md</text>'
        f'<text x="688" y="342" font-size="13" class="mono" fill="{SUCCESS}">+ ## Install</text>'
        f'<text x="688" y="362" font-size="13" class="mono" fill="#FFA9AB">- TODO: write docs</text>'
        f'<rect x="1040" y="378" width="96" height="30" rx="15" style="animation: approve {cycle}s linear infinite"/>'
        f'<text x="1088" y="398" font-size="13" font-weight="600" text-anchor="middle" fill="{INK}">Approve</text>'
        f'<rect x="1144" y="378" width="88" height="30" rx="15" class="raised"/>'
        f'<text x="1188" y="398" font-size="13" text-anchor="middle" fill="{TEXT2}">Undo</text></g>',
        f'<g {anim("done")}><text x="668" y="452" font-size="13" fill="{SUCCESS}">✓ Done. Saved in the journal, one click to undo.</text></g>',
        f'<rect x="664" y="612" width="584" height="40" rx="20" class="raised"/>',
        f'<text x="688" y="637" font-size="14" fill="{TEXT3}">Write a message, even while it works…</text>',
        "</g>",
        # Clipboard history on Super+V.
        f'<g {anim("clip")} filter="url(#shadow)">',
        '<rect x="440" y="180" width="400" height="300" rx="18" class="glass" style="fill: rgba(14,32,50,0.97)"/>',
        f'<text x="464" y="214" font-size="15" font-weight="600">Clipboard</text>',
        f'<text x="816" y="214" font-size="12" text-anchor="end" fill="{TEXT3}">Super+V</text>',
        f'<g {anim("pick")}><rect x="456" y="232" width="368" height="52" rx="12" fill="rgba(199,232,255,0.14)"/></g>',
        f'<text x="476" y="263" font-size="14" class="mono">ssh elmar@build-server</text>',
        f'<rect x="456" y="292" width="368" height="52" rx="12" class="raised"/>',
        f'<text x="476" y="323" font-size="14">https://github.com/…/releases</text>',
        f'<rect x="456" y="352" width="368" height="52" rx="12" class="raised"/>',
        f'<text x="476" y="383" font-size="14">Meeting moved to 15:30</text>',
        f'<text x="476" y="450" font-size="12" fill="{TEXT3}">Enter pastes it back where you were.</text>',
        "</g>",
        # The dock, with a preview of the open windows.
        '<rect x="420" y="680" width="440" height="60" rx="20" class="glass"/>',
        dock_icon(436, ACCENT, "terminal", "terminal"),
        dock_icon(490, "#C9B8F5", "chat"),
        dock_icon(544, "#F5C58F", "browser"),
        dock_icon(598, SUCCESS, "notes"),
        dock_icon(652, "#F3A8C8", "files"),
        dock_icon(706, "#B8D0E0", "settings"),
        f'<rect x="770" y="690" width="1" height="40" fill="rgba(255,255,255,0.2)"/>',
        dock_icon(782, "#E8E8E8", "trash"),
        f'<circle cx="458" cy="736" r="2.5" fill="{TEXT}"/><circle cx="512" cy="736" r="2.5" fill="{TEXT}"/>',
        f'<g {anim("hover")} filter="url(#shadow)">',
        '<rect x="330" y="470" width="260" height="196" rx="16" class="glass" style="fill: rgba(14,32,50,0.97)"/>',
        f'<text x="350" y="498" font-size="13" font-weight="600">Terminal · 2 windows</text>',
        '<rect x="350" y="512" width="104" height="66" rx="8" fill="rgba(8,20,32,0.9)"/>',
        '<rect x="466" y="512" width="104" height="66" rx="8" fill="rgba(8,20,32,0.9)"/>',
        f'<text x="358" y="530" font-size="9" class="mono" fill="{SUCCESS}">~/projects/site</text>',
        f'<text x="474" y="530" font-size="9" class="mono" fill="{SUCCESS}">~/notes</text>',
        f'<text x="350" y="600" font-size="12" fill="{TEXT2}">site — veylctl</text>',
        f'<text x="466" y="600" font-size="12" fill="{TEXT2}">notes — vim</text>',
        f'<text x="350" y="640" font-size="11" fill="{TEXT3}">Desktop 1 · Desktop 2</text>',
        "</g>",
        "</g>",
        '<rect width="1280" height="760" rx="18" fill="none" stroke="rgba(255,255,255,0.12)"/>',
        "</svg>",
    ]
    return "\n".join(parts)


# ---------------------------------------------------------------- the terminal

def update():
    w, line_h, cycle = 860, 26, 16.0
    # (prompt?, text, colour, second it appears). Typed lines are revealed letter by letter.
    lines = [
        (True, "veylctl update --check", TEXT, 0.6),
        (False, "A new version of Veyl is waiting. Run `veylctl update` to get it.", TEXT2, 2.2),
        (True, "veylctl update", TEXT, 3.2),
        (False, "system.update {}", TEXT2, 4.4),
        (False, "Continue? [y/N] y", WARNING, 4.8),
        (False, "Downloading Veyl, checking its signature…", TEXT3, 5.8),
        (False, "Done. Journal entry 0193f2a4.", SUCCESS, 8.0),
        (False, "It takes effect after a restart.", TEXT2, 8.4),
        (True, "systemctl reboot", TEXT, 9.4),
        (False, "", TEXT, 10.6),
        (True, "veylctl update --check", TEXT, 11.2),
        (False, "Veyl is up to date.", SUCCESS, 12.6),
        (False, "# Changed your mind?  veylctl rollback  brings the last version back.", TEXT3, 13.4),
    ]
    h = 70 + line_h * len(lines) + 26
    css = [
        f"text {{ font-family: {MONO}; font-size: 15px; white-space: pre; }}",
        keyframes("cursor", 1.0, [(0, "opacity:1"), (0.5, "opacity:1"), (0.51, "opacity:0"), (1.0, "opacity:0")]),
    ]
    body = []
    for i, (prompt, text, colour, start) in enumerate(lines):
        y = 70 + i * line_h
        name = f"l{i}"
        if prompt:
            typed = 0.045 * len(text)
            css.append(show(f"{name}p", cycle, start - 0.3, fade=0.01))
            css.append(keyframes(f"{name}t", cycle, [
                (0, "width:0"), (start, "width:0"), (start + typed, f"width:{9.1 * len(text) + 4:.0f}px"),
                (cycle - 0.4, f"width:{9.1 * len(text) + 4:.0f}px"), (cycle, "width:0"),
            ]))
            body.append(
                f'<clipPath id="c{i}"><rect x="46" y="{y - 18}" height="26" '
                f'style="animation: {name}t {cycle}s steps({len(text)}, end) infinite"/></clipPath>'
                f'<g style="animation: {name}p {cycle}s linear infinite">'
                f'<text x="24" y="{y}" fill="{SUCCESS}">$</text></g>'
                f'<text x="46" y="{y}" fill="{colour}" clip-path="url(#c{i})">{esc(text)}</text>'
            )
        else:
            css.append(show(name, cycle, start, fade=0.12))
            body.append(f'<text x="24" y="{y}" fill="{colour}" style="animation: {name} {cycle}s linear infinite">{esc(text)}</text>')
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" '
        f'role="img" aria-label="Updating Veyl with veylctl, animated">',
        f"<style>{' '.join(css)}</style>",
        f'<rect width="{w}" height="{h}" rx="14" fill="#0B1B2A"/>',
        f'<rect width="{w}" height="38" rx="14" fill="{SURFACE}"/><rect y="24" width="{w}" height="14" fill="{SURFACE}"/>',
        '<circle cx="22" cy="19" r="6" fill="rgba(255,255,255,0.18)"/><circle cx="42" cy="19" r="6" fill="rgba(255,255,255,0.18)"/>',
        f'<text x="{w / 2}" y="24" fill="{TEXT2}" text-anchor="middle" style="font-family: {FONT}; font-size: 13px">'
        f"Terminal — updating to Veyl {VERSION}</text>",
        *body,
        f'<rect width="{w}" height="{h}" rx="14" fill="none" stroke="rgba(255,255,255,0.1)"/>',
        "</svg>",
    ]
    return "\n".join(parts)


if __name__ == "__main__":
    (HERE / "desktop.svg").write_text(desktop())
    (HERE / "update.svg").write_text(update())
    print("wrote docs/media/desktop.svg and docs/media/update.svg")
