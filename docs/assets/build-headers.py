"""Génère les en-têtes animés du README, un par langue.

Usage : python docs/assets/build-headers.py
Sorties : header.svg (anglais) et header.<lang>.svg à côté de ce script.
Pour changer l'animation ou un texte, modifier ce fichier puis relancer : ne pas éditer les SVG à la main.
"""
import random
from pathlib import Path
from xml.sax.saxutils import escape

OUT = Path(__file__).parent

STRINGS = {
    "en": dict(
        aria="Vocailo: multitrack recording and transcription",
        mic="Microphone", me="Me", voices="2 voices", browser="Browser", paused="paused",
        engine="On this PC", stages=["Voice detection", "Speaker separation", "Whisper"],
        local="local · offline",
        lines=["Shall we start with the demo?", "Sure, I'm sharing my screen.",
               "Great, I'm taking notes.", "Perfect, thanks to you both."],
    ),
    "fr": dict(
        aria="Vocailo : enregistrement multipiste et transcription",
        mic="Micro", me="Moi", voices="2 voix", browser="Navigateur", paused="en pause",
        engine="Sur ce PC", stages=["Détection de la voix", "Séparation des voix", "Whisper"],
        local="local · hors ligne",
        lines=["On commence par la démo ?", "Oui, je partage mon écran.",
               "Parfait, je prends des notes.", "Super, merci à vous deux."],
    ),
    "es": dict(
        aria="Vocailo: grabación multipista y transcripción",
        mic="Micrófono", me="Yo", voices="2 voces", browser="Navegador", paused="en pausa",
        engine="En este PC", stages=["Detección de voz", "Separación de voces", "Whisper"],
        local="local · sin conexión",
        lines=["¿Empezamos con la demo?", "Sí, comparto mi pantalla.",
               "Perfecto, tomo notas.", "Genial, gracias a los dos."],
    ),
    "de": dict(
        aria="Vocailo: Mehrspuraufnahme und Transkription",
        mic="Mikrofon", me="Ich", voices="2 Stimmen", browser="Browser", paused="pausiert",
        engine="Auf diesem PC", stages=["Spracherkennung", "Sprechertrennung", "Whisper"],
        local="lokal · offline",
        lines=["Fangen wir mit der Demo an?", "Ja, ich teile meinen Bildschirm.",
               "Super, ich mache Notizen.", "Perfekt, danke euch beiden."],
    ),
    "pt-BR": dict(
        aria="Vocailo: gravação multipista e transcrição",
        mic="Microfone", me="Eu", voices="2 vozes", browser="Navegador", paused="pausado",
        engine="Neste PC", stages=["Detecção de voz", "Separação de vozes", "Whisper"],
        local="local · offline",
        lines=["Vamos começar pela demo?", "Sim, vou compartilhar a tela.",
               "Ótimo, estou anotando.", "Perfeito, obrigado a vocês dois."],
    ),
    "zh-CN": dict(
        aria="Vocailo：多轨录音与转录",
        mic="麦克风", me="我", voices="2 个声音", browser="浏览器", paused="已暂停",
        engine="本机", stages=["语音检测", "说话人分离", "Whisper"],
        local="本地 · 离线",
        lines=["我们先从演示开始吧？", "好的，我来共享屏幕。",
               "很好，我来做笔记。", "太好了，谢谢你们两位。"],
    ),
}

VIOLET, PINK, ORANGE, SKY = "#8b5cf6", "#ec4899", "#f59e0b", "#38bdf8"
LOOP = 12  # secondes

STYLE = f"""
  text {{ font-family: "Segoe UI", system-ui, -apple-system, "Microsoft YaHei", "PingFang SC", sans-serif; }}
  .title {{ font-size: 15px; fill: #e8e8f0; font-weight: 600; }}
  .lbl {{ font-size: 14px; fill: #e8e8f0; }}
  .muted {{ font-size: 12px; fill: #8b8b9e; }}
  .mono {{ font-family: Consolas, ui-monospace, monospace; }}
  .ts {{ font-size: 12px; fill: #8b8b9e; font-family: Consolas, ui-monospace, monospace; }}
  .who {{ font-size: 13px; font-weight: 700; }}
  .txt {{ font-size: 15px; fill: #e8e8f0; }}
  .b {{ transform-box: fill-box; transform-origin: center; animation: wave 1s ease-in-out infinite alternate; }}
  @keyframes wave {{ from {{ transform: scaleY(.25); }} to {{ transform: scaleY(1); }} }}
  .rec {{ animation: rec 1.2s ease-in-out infinite; }}
  @keyframes rec {{ 50% {{ opacity: .25; }} }}
  .flow {{ stroke-dasharray: 6 8; animation: flow 1s linear infinite; }}
  @keyframes flow {{ to {{ stroke-dashoffset: -14; }} }}
  .stage {{ animation: stage 3s ease-in-out infinite; }}
  @keyframes stage {{ 0%, 100% {{ opacity: .35; }} 15%, 35% {{ opacity: 1; }} 55% {{ opacity: .35; }} }}
  .line, .file {{ opacity: 0; animation: show {LOOP}s cubic-bezier(.22,1,.36,1) infinite; }}
  @keyframes show {{ 0% {{ opacity: 0; transform: translateY(10px); }} 5%, 82% {{ opacity: 1; transform: none; }} 90%, 100% {{ opacity: 0; }} }}
  .scan {{ animation: scan 2.4s linear infinite; }}
  @keyframes scan {{ from {{ transform: translateX(0); }} to {{ transform: translateX(300px); }} }}
  @media (prefers-reduced-motion: reduce) {{
    .b, .rec, .flow, .stage, .scan {{ animation: none; }}
    .line, .file {{ animation: none; opacity: 1; }}
  }}
"""


def bars(rng, x0, cy, color_at, dim=False):
    out = []
    for i in range(42):
        x = x0 + i * 7
        h = rng.uniform(6, 32)
        op = ' opacity=".3"' if dim else ""
        out.append(
            f'<rect class="b"{op} x="{x}" y="{cy - h / 2:.1f}" width="4" height="{h:.1f}" rx="2" '
            f'fill="{color_at(i)}" style="animation-duration:{rng.uniform(.6, 1.4):.2f}s;'
            f'animation-delay:-{rng.uniform(0, 1):.2f}s"/>'
        )
    return "\n".join(out)


def track(rng, y, name, sub, color_at, dim=False):
    return f"""<g>
  <rect x="64" y="{y}" width="432" height="58" rx="12" fill="#1a1a24"/>
  <text x="82" y="{y + 26}" class="lbl">{escape(name)}</text><text x="82" y="{y + 45}" class="muted">{escape(sub)}</text>
{bars(rng, 186, y + 29, color_at, dim)}
</g>"""


def build(s):
    rng = random.Random(7)  # même forme d'onde dans toutes les langues
    who = [(s["me"], VIOLET), ("Alice", PINK), ("Bob", ORANGE), (s["me"], VIOLET)]
    times = ["00:02", "00:05", "00:08", "00:11"]
    lines = []
    for i, ((name, col), ts, txt) in enumerate(zip(who, times, s["lines"])):
        y = 140 + i * 62
        lines.append(f"""<g class="line" style="animation-delay:{1.5 + i * 1.3:.1f}s">
  <rect x="742" y="{y - 14}" width="3" height="40" rx="1.5" fill="{col}"/>
  <text x="756" y="{y}" class="ts">{ts}</text>
  <text x="806" y="{y}" class="who" fill="{col}">{escape(name)}</text>
  <text x="756" y="{y + 22}" class="txt">{escape(txt)}</text>
</g>""")

    stages = []
    for i, label in enumerate(s["stages"]):
        y = 176 + i * 44
        stages.append(f"""<g class="stage" style="animation-delay:{i}s">
  <rect x="548" y="{y}" width="132" height="32" rx="16" fill="#1a1a24" stroke="url(#g)"/>
  <text x="614" y="{y + 20}" class="muted" text-anchor="middle" style="fill:#e8e8f0">{escape(label)}</text>
</g>""")

    files = []
    for i, (name, w) in enumerate([("mix.mp3", 84), ("discord.mp3", 104), ("transcript.md", 120)]):
        x = [742, 834, 946][i]
        files.append(f"""<g class="file" style="animation-delay:{6.8 + i * .4:.1f}s">
  <rect x="{x}" y="362" width="{w}" height="24" rx="12" fill="#1a1a24" stroke="#262633"/>
  <text x="{x + w / 2}" y="378" class="muted mono" text-anchor="middle">{name}</text>
</g>""")

    # Piste Discord : deux voix, la diarisation les sépare en deux couleurs.
    discord_color = lambda i: PINK if (i // 7) % 2 == 0 else ORANGE

    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 440" width="1200" height="440" role="img" aria-label="{escape(s['aria'])}">
<style>{STYLE}</style>
<defs>
  <linearGradient id="g" x1="0" x2="1"><stop offset="0" stop-color="{VIOLET}"/><stop offset="1" stop-color="{PINK}"/></linearGradient>
  <linearGradient id="sc" x1="0" x2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff" stop-opacity=".12"/></linearGradient>
  <radialGradient id="glow" cx=".5" cy="0" r=".8"><stop offset="0" stop-color="{VIOLET}" stop-opacity=".25"/><stop offset="1" stop-color="{VIOLET}" stop-opacity="0"/></radialGradient>
  <clipPath id="tracks"><rect x="186" y="110" width="296" height="230"/></clipPath>
</defs>
<rect width="1200" height="440" rx="24" fill="#0b0b10"/>
<rect width="1200" height="440" rx="24" fill="url(#glow)"/>

<rect x="40" y="40" width="480" height="360" rx="18" fill="#13131b" stroke="#262633"/>
<text x="64" y="76" class="title">Vocailo</text>
<rect x="404" y="58" width="92" height="26" rx="13" fill="#ef4444" fill-opacity=".15"/>
<circle class="rec" cx="422" cy="71" r="5" fill="#ef4444"/>
<text x="434" y="76" class="lbl" style="fill:#ef4444;font-weight:700">REC</text>
<text x="64" y="102" class="ts" style="font-size:14px">00:12:48</text>
{track(rng, 120, s["mic"], s["me"], lambda i: VIOLET)}
{track(rng, 192, "Discord", s["voices"], discord_color)}
{track(rng, 264, s["browser"], s["paused"], lambda i: SKY, dim=True)}
<g clip-path="url(#tracks)"><rect class="scan" x="126" y="110" width="60" height="230" fill="url(#sc)"/></g>
<text x="64" y="370" class="muted">WAV 48 kHz · 1 / app</text>

<path class="flow" d="M520 220 L544 220" stroke="url(#g)" stroke-width="3" fill="none"/>
<text x="614" y="150" class="muted" text-anchor="middle">{escape(s['engine'])}</text>
<path d="M609 124 v-5 a5 5 0 0 1 10 0 v5" stroke="#8b8b9e" stroke-width="2" fill="none"/>
<rect x="606" y="124" width="16" height="12" rx="3" fill="#8b8b9e"/>
{chr(10).join(stages)}
<path class="flow" d="M684 220 L708 220" stroke="url(#g)" stroke-width="3" fill="none"/>
<path d="M702 212 L712 220 L702 228" stroke="{PINK}" stroke-width="3" fill="none" stroke-linecap="round"/>

<rect x="716" y="40" width="444" height="360" rx="18" fill="#13131b" stroke="#262633"/>
<text x="742" y="76" class="title">transcript.md</text>
<text x="1134" y="76" class="muted" text-anchor="end">{escape(s['local'])}</text>
<line x1="742" y1="96" x2="1134" y2="96" stroke="#262633"/>
{chr(10).join(lines)}
{chr(10).join(files)}
</svg>
"""


for lang, s in STRINGS.items():
    name = "header.svg" if lang == "en" else f"header.{lang}.svg"
    (OUT / name).write_text(build(s), encoding="utf-8", newline="\n")
    print(name)
