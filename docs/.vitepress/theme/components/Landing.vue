<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from 'vue'
import { withBase } from 'vitepress'

const repo = 'https://github.com/yogasw/DockPanda'
const tab = ref<'curl' | 'sdk'>('curl')

// ---- live app mock: a small scripted loop (client only, off for reduced motion)
const apps = [
  { tag: 'wick', url: 'wick.example.com/chats', dock: 2 },
  { tag: 'docs', url: 'docs.example.com/report', dock: 4 },
  { tag: 'mail', url: 'mail.example.com/inbox', dock: 3 }
]
const events = [
  { c: 'POST /v1/windows', b: '201', k: 'ok' },
  { c: 'panel.navigated', b: 'docs', k: 'blue' },
  { c: 'panel.title', b: '(3) Inbox', k: 'pink' },
  { c: 'panel.newWindow', b: 'tab', k: 'amber' },
  { c: 'PATCH /v1/panels/layout', b: '200', k: 'ok' }
]
const app = ref(0)
const typed = ref(apps[0].url)
const bubbles = ref(3)
const bars = ref([40, 68, 52, 86, 60])
const ev = ref(0)
const badge = ref(true)
const clicking = ref(false)
let ticker: ReturnType<typeof setInterval> | undefined
let typer: ReturnType<typeof setInterval> | undefined

function typeUrl(url: string) {
  clearInterval(typer)
  let i = 0
  typed.value = ''
  typer = setInterval(() => {
    typed.value = url.slice(0, ++i)
    if (i >= url.length) clearInterval(typer)
  }, 38)
}
onMounted(() => {
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return
  let t = 0
  bubbles.value = 0
  ticker = setInterval(() => {
    t++
    const phase = t % 8
    if (phase === 0) {
      app.value = (app.value + 1) % apps.length
      clicking.value = true
      setTimeout(() => (clicking.value = false), 350)
      typeUrl(apps[app.value].url)
      if (apps[app.value].tag === 'mail') badge.value = false
      if (app.value === 0) { bubbles.value = 0; badge.value = true }
      ev.value = app.value === 1 ? 1 : app.value === 2 ? 2 : 0
    } else if (phase === 1 && apps[app.value].tag === 'docs') {
      bars.value = bars.value.map(() => 30 + Math.round(Math.random() * 62))
    } else if (phase <= 4 && apps[app.value].tag !== 'docs') {
      bubbles.value = Math.min(4, bubbles.value + 1)
    } else if (phase === 5) {
      ev.value = app.value === 2 ? 3 : 4
    }
  }, 1100)
})
onBeforeUnmount(() => { clearInterval(ticker); clearInterval(typer) })

const steps = [
  {
    n: '1',
    title: 'Open a site',
    text: 'Type a URL, pick a profile, save it as a shortcut. It lives in the dock and survives restarts.'
  },
  {
    n: '2',
    title: 'Pair and authorize',
    text: 'Copy the local token, pair the websites you trust, and keep everything on 127.0.0.1.'
  },
  {
    n: '3',
    title: 'Drive it from code',
    text: 'Open pages as panels, arrange the layout and listen to events from your app or the SDK.'
  }
]

const features = [
  {
    icon: 'profiles',
    title: 'Profiles',
    text: 'Separate cookies, storage and logins per profile. Two accounts on one site, side by side.',
    href: '/guide/profiles'
  },
  {
    icon: 'panels',
    title: 'Panels',
    text: 'Pages live as panels in one workspace. Move, resize, hide and maximize with an atomic layout.',
    href: '/guide/panels'
  },
  {
    icon: 'api',
    title: 'Local API',
    text: 'A bearer-token HTTP API on loopback with OpenAPI 3.1, stable error codes and SSE events.',
    href: '/reference/api'
  },
  {
    icon: 'sdk',
    title: 'SDK',
    text: 'A typed ESM client for Node and the browser. Capabilities, shortcuts, panels and events.',
    href: '/reference/sdk'
  },
  {
    icon: 'ext',
    title: 'Extensions',
    text: 'Load a Manifest V3 extension from a local folder and scope it to a single profile.',
    href: '/guide/extensions'
  },
  {
    icon: 'os',
    title: 'Cross-platform',
    text: 'Windows MSI and EXE, macOS DMG, Linux DEB and AppImage, with published checksums.',
    href: '/guide/install'
  }
]
</script>

<template>
  <div class="dp">
    <!-- HERO -->
    <section class="hero">
      <div class="glow glow-a" aria-hidden="true"></div>
      <div class="glow glow-b" aria-hidden="true"></div>
      <div class="grid-bg" aria-hidden="true"></div>
      <div class="wrap hero-inner">
        <div class="hero-copy">
          <a class="pill" :href="withBase('/guide/pair-a-website')">
            <span class="pill-new">New</span> Pair a website with CORS and Private Network Access
            <span aria-hidden="true">→</span>
          </a>
          <h1>
            The desktop launcher for your <span class="grad">web workspace</span>
          </h1>
          <p class="lead">
            DockPanda is a fast, local-first browser launcher. Profiles keep logins apart, panels keep
            everything in one window, and a loopback API lets your apps open pages for you.
          </p>
          <div class="cta">
            <a class="btn btn-primary" :href="`${repo}/releases`" target="_blank" rel="noreferrer">
              <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M12 4v11m0 0 4.5-4.5M12 15l-4.5-4.5M5 19h14"/></svg>
              Download
            </a>
            <a class="btn btn-ghost" :href="withBase('/guide/quick-start')">Get started</a>
            <a class="btn btn-link" :href="repo" target="_blank" rel="noreferrer">GitHub</a>
          </div>
          <ul class="os-list" aria-label="Supported platforms">
            <li>Windows</li>
            <li>macOS</li>
            <li>Linux</li>
          </ul>
        </div>

        <!-- APP MOCK -->
        <div class="mock-wrap" aria-hidden="true">
          <div class="mock">
            <div class="m-title">
              <span class="m-dots"><i></i><i></i><i></i></span>
              <span class="m-name">DockPanda · work</span>
              <span class="m-spacer"></span>
            </div>
            <div class="m-bar">
              <svg viewBox="0 0 24 24" class="m-ic"><path d="m14 6-6 6 6 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>
              <svg viewBox="0 0 24 24" class="m-ic dim"><path d="m10 6 6 6-6 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>
              <svg viewBox="0 0 24 24" class="m-ic"><path d="M19 12a7 7 0 1 1-2.1-5M19 5v4h-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>
              <span class="m-addr"><i class="m-lock"></i>{{ typed }}<i class="m-caret"></i></span>
              <span class="m-prof"><i></i>work</span>
            </div>
            <div class="m-body">
              <div class="m-dock">
                <span class="d d1"><svg viewBox="0 0 64 64"><circle cx="14" cy="14" r="9" fill="currentColor"/><circle cx="50" cy="14" r="9" fill="currentColor"/><rect x="6" y="9" width="52" height="46" rx="23" fill="currentColor"/></svg></span>
                <span class="d d2" :class="{ on: apps[app].dock === 2, tap: clicking && apps[app].dock === 2 }"><b></b></span>
                <span class="d d3" :class="{ on: apps[app].dock === 3, tap: clicking && apps[app].dock === 3 }"><b></b><em v-if="badge"></em></span>
                <span class="d d4" :class="{ on: apps[app].dock === 4, tap: clicking && apps[app].dock === 4 }"><b></b></span>
                <span class="d d5">+</span>
              </div>
              <div class="m-work">
                <div class="m-panel p1" :class="{ focus: apps[app].tag !== 'docs' }">
                  <div class="p-head"><span class="p-tag" :class="{ pink: apps[app].tag === 'mail' }">{{ apps[app].tag === 'mail' ? 'mail' : 'wick' }}</span><span class="p-x"></span></div>
                  <div class="bub b-l" :class="{ show: bubbles >= 1 }"></div>
                  <div class="bub b-r" :class="{ show: bubbles >= 2 }"></div>
                  <div class="bub b-l short" :class="{ show: bubbles >= 3 }"></div>
                  <div class="bub b-r short2" :class="{ show: bubbles >= 4 }"></div>
                  <div class="typing" :class="{ show: bubbles < 4 }"><i></i><i></i><i></i></div>
                  <div class="p-input"></div>
                </div>
                <div class="m-panel p2" :class="{ focus: apps[app].tag === 'docs' }">
                  <div class="p-head"><span class="p-tag alt">docs</span><span class="p-x"></span></div>
                  <div class="ln w80"></div>
                  <div class="ln w60"></div>
                  <div class="bars"><i v-for="(h, i) in bars" :key="i" :style="{ height: h + '%' }"></i></div>
                </div>
              </div>
            </div>
          </div>
          <Transition name="pop" mode="out-in">
            <div class="toast t1" :key="ev"><span class="ok" :class="events[ev].k"></span><code>{{ events[ev].c }}</code><b :class="events[ev].k">{{ events[ev].b }}</b></div>
          </Transition>
          <Transition name="pop" mode="out-in">
            <div class="toast t2" :key="app"><span class="ok blue"></span><code>panel.focus</code><b class="blue">{{ apps[app].tag }}</b></div>
          </Transition>
        </div>
      </div>
    </section>

    <!-- HOW IT WORKS -->
    <section class="section">
      <div class="wrap">
        <p class="eyebrow">How it works</p>
        <h2>From a URL to an automated workspace in three steps</h2>
        <ol class="steps">
          <li v-for="s in steps" :key="s.n" class="step">
            <span class="step-n">{{ s.n }}</span>
            <h3>{{ s.title }}</h3>
            <p>{{ s.text }}</p>
          </li>
        </ol>
      </div>
    </section>

    <!-- FEATURES -->
    <section class="section alt">
      <div class="wrap">
        <p class="eyebrow">Features</p>
        <h2>Everything a launcher needs, nothing it doesn't</h2>
        <div class="features">
          <a v-for="f in features" :key="f.title" class="card" :href="withBase(f.href)">
            <span class="ficon" :class="f.icon">
              <svg v-if="f.icon === 'profiles'" viewBox="0 0 24 24"><circle cx="9" cy="8" r="3.2"/><path d="M3 19c.6-3.2 3-5 6-5s5.4 1.8 6 5"/><circle cx="17.5" cy="9" r="2.4"/><path d="M16.5 14.2c2.4.2 4 1.7 4.5 4.3"/></svg>
              <svg v-else-if="f.icon === 'panels'" viewBox="0 0 24 24"><rect x="3" y="4" width="8" height="16" rx="2"/><rect x="13" y="4" width="8" height="7" rx="2"/><rect x="13" y="13" width="8" height="7" rx="2"/></svg>
              <svg v-else-if="f.icon === 'api'" viewBox="0 0 24 24"><path d="m8 8-4 4 4 4M16 8l4 4-4 4M13.5 5l-3 14"/></svg>
              <svg v-else-if="f.icon === 'sdk'" viewBox="0 0 24 24"><path d="M12 3 4 7.5v9L12 21l8-4.5v-9z"/><path d="m4 7.5 8 4.5 8-4.5M12 12v9"/></svg>
              <svg v-else-if="f.icon === 'ext'" viewBox="0 0 24 24"><path d="M10 4h4v3a2 2 0 1 0 4 0h2v6h-3a2 2 0 1 0 0 4h3v3H4V4z" transform="translate(-1 -1)"/></svg>
              <svg v-else viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/></svg>
            </span>
            <h3>{{ f.title }}</h3>
            <p>{{ f.text }}</p>
            <span class="more">Learn more →</span>
          </a>

          <a class="card wick" :href="withBase('/guide/wick')">
            <div class="wick-copy">
              <span class="ficon wickic">
                <svg viewBox="0 0 24 24"><path d="M12 3c2.2 3 4 5 4 8a4 4 0 1 1-8 0c0-3 1.8-5 4-8z"/><path d="M12 15v6"/></svg>
              </span>
              <h3>Built for wick</h3>
              <p>
                Add your self-hosted wick server as a shortcut, open it fullscreen in its own profile, and
                let wick open chats and links as DockPanda panels through the loopback API.
              </p>
              <span class="more">Use with wick →</span>
            </div>
            <div class="wick-flow" aria-hidden="true">
              <span class="node n1">wick<br /><small>https://wick.example.com</small></span>
              <span class="edge"></span>
              <span class="node n2">DockPanda<br /><small>127.0.0.1:19340</small></span>
              <span class="edge"></span>
              <span class="node n3">Panels<br /><small>chats · links</small></span>
            </div>
          </a>
        </div>
      </div>
    </section>

    <!-- CODE -->
    <section class="section">
      <div class="wrap code-grid">
        <div class="code-copy">
          <p class="eyebrow">Local API</p>
          <h2>One request opens a page</h2>
          <p class="muted">
            Every success creates a panel in the launcher window. Authenticate with the local bearer token
            and you get a stable <code>windowId</code> back. Errors use stable codes you can branch on.
          </p>
          <ul class="ticks">
            <li>Loopback only, token on every request</li>
            <li>CORS allowlist of paired origins</li>
            <li>Server-sent events with replay</li>
          </ul>
          <a class="btn btn-ghost" :href="withBase('/reference/api')">Read the API reference</a>
        </div>
        <div class="code-card">
          <div class="code-tabs" role="tablist">
            <button role="tab" :aria-selected="tab === 'curl'" :class="{ on: tab === 'curl' }" @click="tab = 'curl'">curl</button>
            <button role="tab" :aria-selected="tab === 'sdk'" :class="{ on: tab === 'sdk' }" @click="tab = 'sdk'">SDK</button>
          </div>
          <div v-if="tab === 'curl'"><pre v-pre><code><span class="c">$ </span><span class="k">curl</span> -X POST http://127.0.0.1:19340/v1/windows \
  -H <span class="s">"Authorization: Bearer $DOCKPANDA_TOKEN"</span> \
  -H <span class="s">"Content-Type: application/json"</span> \
  -d <span class="s">'{"url":"https://example.com","profile":"work"}'</span>

<span class="c">HTTP/1.1 201 Created</span>
{ <span class="p">"windowId"</span>: <span class="s">"win-42"</span>, <span class="p">"profile"</span>: <span class="s">"work"</span> }</code></pre></div>
          <div v-else><pre v-pre><code><span class="k">import</span> { DockPandaClient } <span class="k">from</span> <span class="s">"@dockpanda/sdk"</span>;

<span class="k">const</span> client = <span class="k">new</span> DockPandaClient({ token });
<span class="k">const</span> { windowId } = <span class="k">await</span> client.open({
  <span class="p">url</span>: <span class="s">"https://example.com"</span>,
  <span class="p">profile</span>: <span class="s">"work"</span>
});

<span class="c">// → "win-42"</span></code></pre></div>
        </div>
      </div>
    </section>

    <!-- CTA -->
    <section class="section">
      <div class="wrap">
        <div class="band">
          <div>
            <h2>Get DockPanda</h2>
            <p>Installers for every platform, with a SHA256SUMS file to verify the download.</p>
          </div>
          <div class="band-btns">
            <a class="btn btn-primary" :href="`${repo}/releases`" target="_blank" rel="noreferrer">Download from GitHub</a>
            <a class="btn btn-ghost-on" :href="withBase('/guide/install')">Install guide</a>
          </div>
        </div>
      </div>
    </section>

    <!-- FOOTER -->
    <footer class="foot">
      <div class="wrap foot-grid">
        <div class="foot-brand">
          <img :src="withBase('/logo.svg')" alt="" width="28" height="28" />
          <strong>DockPanda</strong>
          <p>A desktop browser launcher with local profiles and a loopback API.</p>
        </div>
        <nav aria-label="Guide">
          <h4>Guide</h4>
          <a :href="withBase('/guide/introduction')">Introduction</a>
          <a :href="withBase('/guide/install')">Install</a>
          <a :href="withBase('/guide/quick-start')">Quick start</a>
          <a :href="withBase('/guide/wick')">Use with wick</a>
        </nav>
        <nav aria-label="Reference">
          <h4>Reference</h4>
          <a :href="withBase('/reference/api')">Local API</a>
          <a :href="withBase('/reference/sdk')">SDK</a>
          <a :href="withBase('/reference/events')">Events</a>
          <a :href="withBase('/reference/launcher-toml')">launcher.toml</a>
        </nav>
        <nav aria-label="Project">
          <h4>Project</h4>
          <a :href="withBase('/project/tasks')">Tasks &amp; roadmap</a>
          <a :href="withBase('/project/contributing')">Contributing</a>
          <a :href="withBase('/project/changelog')">Changelog</a>
          <a :href="repo" target="_blank" rel="noreferrer">GitHub</a>
        </nav>
      </div>
      <p class="foot-note wrap">Built with Rust and Tauri. Docs powered by VitePress.</p>
    </footer>
  </div>
</template>

<style scoped>
.dp {
  --ink: #1b2a32;
  --teal: #12a89d;
  --bg: #f7fafb;
  --bg-alt: #eef4f6;
  --card: #ffffff;
  --line: rgba(27, 42, 50, 0.12);
  --text: #16232b;
  --muted: #52646e;
  --glow-1: rgba(18, 168, 157, 0.32);
  --glow-2: rgba(99, 102, 241, 0.22);
  --shadow: 0 24px 60px -24px rgba(27, 42, 50, 0.35), 0 2px 6px rgba(27, 42, 50, 0.06);
  background: var(--bg);
  color: var(--text);
  overflow-x: clip;
  line-height: 1.55;
}
:global(.dark .dp) {
  --bg: #0b1317;
  --bg-alt: #0f1a20;
  --card: #121f26;
  --line: rgba(255, 255, 255, 0.1);
  --text: #e8f1f4;
  --muted: #9bb0ba;
  --glow-1: rgba(18, 168, 157, 0.38);
  --glow-2: rgba(99, 102, 241, 0.3);
  --shadow: 0 28px 70px -24px rgba(0, 0, 0, 0.8), 0 0 0 1px rgba(255, 255, 255, 0.04);
}

.wrap { max-width: 1152px; margin: 0 auto; padding: 0 24px; }
a { text-decoration: none; }
h1, h2, h3, h4, p, ul, ol { margin: 0; }
code { font-family: var(--vp-font-family-mono); }

/* ---------- hero ---------- */
.hero { position: relative; padding: 64px 0 72px; isolation: isolate; overflow: hidden; }
.glow { position: absolute; border-radius: 50%; filter: blur(80px); z-index: -1; pointer-events: none; }
.glow-a { width: 520px; height: 520px; left: -140px; top: -160px; background: var(--glow-1); }
.glow-b { width: 560px; height: 560px; right: -160px; top: 40px; background: var(--glow-2); animation: drift 14s ease-in-out infinite alternate; }
.grid-bg {
  position: absolute; inset: 0; z-index: -1; pointer-events: none;
  background-image: linear-gradient(var(--line) 1px, transparent 1px), linear-gradient(90deg, var(--line) 1px, transparent 1px);
  background-size: 44px 44px;
  mask-image: radial-gradient(ellipse 70% 60% at 50% 30%, #000 20%, transparent 75%);
  -webkit-mask-image: radial-gradient(ellipse 70% 60% at 50% 30%, #000 20%, transparent 75%);
  opacity: 0.55;
}
.hero-inner { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.08fr); gap: 56px; align-items: center; }
.pill {
  display: inline-flex; align-items: center; gap: 8px; max-width: 100%;
  padding: 5px 14px 5px 6px; border-radius: 999px; font-size: 13px; color: var(--muted);
  background: color-mix(in srgb, var(--card) 80%, transparent); border: 1px solid var(--line);
  backdrop-filter: blur(6px); transition: border-color .2s, color .2s;
}
.pill:hover { border-color: var(--teal); color: var(--text); }
.pill-new { background: var(--teal); color: #04211e; font-weight: 700; font-size: 11px; letter-spacing: .04em; text-transform: uppercase; padding: 2px 8px; border-radius: 999px; flex: none; }
h1 { margin-top: 20px; font-size: clamp(2.15rem, 7.4vw, 3.7rem); line-height: 1.06; letter-spacing: -0.03em; font-weight: 800; }
.grad { background: linear-gradient(100deg, #0e988c 0%, #2dd4bf 45%, #6366f1 100%); -webkit-background-clip: text; background-clip: text; color: transparent; }
.lead { margin-top: 20px; font-size: clamp(1rem, 2.6vw, 1.18rem); color: var(--muted); max-width: 34em; }
.cta { margin-top: 28px; display: flex; flex-wrap: wrap; gap: 12px; align-items: center; }
.btn {
  display: inline-flex; align-items: center; justify-content: center; gap: 8px; min-height: 46px; padding: 0 22px;
  border-radius: 12px; font-weight: 650; font-size: 15px; border: 1px solid transparent; cursor: pointer;
  transition: transform .15s, box-shadow .2s, background .2s, border-color .2s;
}
.btn:focus-visible, .card:focus-visible, .pill:focus-visible, .code-tabs button:focus-visible { outline: 2px solid var(--teal); outline-offset: 3px; }
.btn-primary { background: linear-gradient(135deg, #14b8a6, #0e988c); color: #031b19; box-shadow: 0 10px 28px -10px rgba(18, 168, 157, .75); }
.btn-primary:hover { transform: translateY(-1px); box-shadow: 0 14px 32px -10px rgba(18, 168, 157, .9); }
.btn-ghost { border-color: var(--line); color: var(--text); background: color-mix(in srgb, var(--card) 70%, transparent); }
.btn-ghost:hover { border-color: var(--teal); }
.btn-link { color: var(--muted); padding: 0 8px; }
.btn-link:hover { color: var(--text); }
.os-list { list-style: none; padding: 0; margin-top: 26px; display: flex; flex-wrap: wrap; gap: 8px 18px; font-size: 13px; color: var(--muted); }
.os-list li::before { content: ''; display: inline-block; width: 6px; height: 6px; border-radius: 50%; background: var(--teal); margin-right: 8px; vertical-align: middle; }

/* ---------- app mock ---------- */
.mock-wrap { position: relative; container-type: inline-size; padding: 0 0 26px; }
.mock {
  --m-bg: #ffffff; --m-bar: #eef3f5; --m-line: rgba(27, 42, 50, .12); --m-ink: #1b2a32; --m-soft: #e3ebee; --m-body: #f4f8f9;
  background: var(--m-bg); border: 1px solid var(--m-line); border-radius: 14px; box-shadow: var(--shadow); overflow: hidden;
  font-size: clamp(8px, 2.6cqw, 12px); color: var(--m-ink); transform: perspective(1400px) rotateY(-5deg) rotateX(2deg); transition: transform .5s;
}
:global(.dark .mock) { --m-bg: #101c22; --m-bar: #16262e; --m-line: rgba(255,255,255,.1); --m-ink: #e6f0f3; --m-soft: #1d3039; --m-body: #0c161b; }
.mock-wrap:hover .mock { transform: none; }
.m-title { display: flex; align-items: center; height: 2.9em; padding: 0 1em; background: var(--m-bar); border-bottom: 1px solid var(--m-line); }
.m-dots { display: flex; gap: .55em; width: 5em; }
.m-dots i { width: .85em; height: .85em; border-radius: 50%; background: #ff6159; }
.m-dots i:nth-child(2) { background: #ffbd2e; } .m-dots i:nth-child(3) { background: #28c940; }
.m-name { flex: 1; text-align: center; font-weight: 600; opacity: .75; }
.m-spacer { width: 5em; }
.m-bar { display: flex; align-items: center; gap: .9em; height: 3.4em; padding: 0 1em; border-bottom: 1px solid var(--m-line); }
.m-ic { width: 1.6em; height: 1.6em; flex: none; opacity: .8; } .m-ic.dim { opacity: .35; }
.m-addr { flex: 1; min-width: 0; display: flex; align-items: center; gap: .7em; height: 2.2em; padding: 0 1em; border-radius: 99px; background: var(--m-soft); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.m-lock { width: .8em; height: .8em; border-radius: 2px; background: var(--teal); flex: none; }
.m-prof { display: flex; align-items: center; gap: .55em; height: 2.2em; padding: 0 1em; border-radius: 99px; background: rgba(18, 168, 157, .16); color: #0b8479; font-weight: 700; }
:global(.dark .m-prof) { color: #5eead4; }
.m-prof i { width: .9em; height: .9em; border-radius: 50%; background: var(--teal); }
.m-body { display: flex; background: var(--m-body); min-height: 27em; }
.m-dock { width: 5.4em; flex: none; display: flex; flex-direction: column; align-items: center; gap: 1em; padding: 1.2em 0; border-right: 1px solid var(--m-line); background: var(--m-bar); }
.d { position: relative; width: 3.4em; height: 3.4em; border-radius: 1em; display: grid; place-items: center; background: var(--m-soft); }
.d b { width: 1.5em; height: 1.5em; border-radius: .5em; background: #6366f1; }
.d2 b { background: #f59e0b; } .d3 b { background: #ec4899; } .d4 b { background: #0ea5e9; }
.d1 { background: var(--ink); color: #fff; } .d1 svg { width: 2em; height: 2em; }
:global(.dark .d1) { background: #e8f1f4; color: #1b2a32; }
.d.on::before { content: ''; position: absolute; left: -1.2em; top: 50%; width: .35em; height: 1.6em; transform: translateY(-50%); border-radius: 0 4px 4px 0; background: var(--teal); }
.d em { position: absolute; right: -.3em; top: -.3em; width: 1.1em; height: 1.1em; border-radius: 50%; background: #ef4444; border: .2em solid var(--m-bar); animation: ping 2.4s ease-in-out infinite; }
.d5 { background: transparent; border: 1.5px dashed var(--m-line); opacity: .7; font-size: 1.4em; }
.m-work { flex: 1; min-width: 0; display: grid; grid-template-columns: 1.15fr 1fr; gap: .9em; padding: .9em; }
.m-panel { background: var(--m-bg); border: 1px solid var(--m-line); border-radius: .9em; padding: .9em; display: flex; flex-direction: column; gap: .7em; min-width: 0; }
.p-head { display: flex; justify-content: space-between; align-items: center; }
.p-tag { padding: .2em .8em; border-radius: 99px; background: rgba(18, 168, 157, .18); color: #0b8479; font-weight: 700; font-size: .9em; }
:global(.dark .p-tag) { color: #5eead4; }
.p-tag.alt { background: rgba(99, 102, 241, .18); color: #4f46e5; } :global(.dark .p-tag.alt) { color: #a5b4fc; }
.p-x { width: 1.3em; height: 1.3em; border-radius: 50%; background: var(--m-soft); }
.bub { height: 2.4em; width: 78%; border-radius: .9em .9em .9em .2em; background: var(--m-soft); }
.b-r { align-self: flex-end; width: 62%; border-radius: .9em .9em .2em .9em; background: rgba(18, 168, 157, .55); }
.b-l.short { width: 48%; height: 1.8em; }
.p-input { margin-top: auto; height: 2.4em; border-radius: .8em; border: 1.5px solid var(--m-line); position: relative; }
.p-input::after { content: ''; position: absolute; left: .9em; top: 50%; width: 1px; height: 1.1em; background: var(--teal); transform: translateY(-50%); animation: blink 1.1s steps(1) infinite; }
.ln { height: .9em; border-radius: 99px; background: var(--m-soft); } .w80 { width: 82%; } .w60 { width: 58%; }
.bars { margin-top: auto; height: 9em; display: flex; align-items: flex-end; gap: .7em; }
.bars i { flex: 1; transition: height .9s cubic-bezier(.2,.8,.2,1); border-radius: .5em .5em .2em .2em; background: linear-gradient(180deg, #818cf8, #6366f1); transform-origin: bottom; animation: grow 1.2s cubic-bezier(.2,.8,.2,1) both; }
.bars i:nth-child(2) { animation-delay: .08s; } .bars i:nth-child(3) { animation-delay: .16s; } .bars i:nth-child(4) { animation-delay: .24s; } .bars i:nth-child(5) { animation-delay: .32s; }
.toast {
  position: absolute; display: flex; align-items: center; gap: .7em; padding: .7em 1.1em; border-radius: 12px;
  background: #0f1a20; color: #e8f1f4; border: 1px solid rgba(255,255,255,.12); box-shadow: 0 16px 36px -12px rgba(0,0,0,.55);
  font-size: clamp(10px, 3cqw, 13px); white-space: nowrap;
}
.toast code { color: #b6f3ea; } .toast b { color: #86efac; font-weight: 700; }
.toast .ok { width: .7em; height: .7em; border-radius: 50%; background: #4ade80; box-shadow: 0 0 0 4px rgba(74,222,128,.2); }
.toast .ok.blue { background: #60a5fa; box-shadow: 0 0 0 4px rgba(96,165,250,.2); }
.t1 { right: -2%; bottom: 0; animation: float 6s ease-in-out infinite; }
.t2 { left: 6%; bottom: 14%; animation: float 7s ease-in-out -2s infinite; }


/* live mock */
.m-caret { width: 1px; height: 1.1em; margin-left: -.5em; background: var(--m-ink); animation: blink 1s steps(1) infinite; }
.d { transition: transform .2s, background .3s; }
.d.tap { transform: scale(.86); }
.d.on::before { transition: top .3s; }
.m-panel { transition: box-shadow .35s, border-color .35s, transform .35s; }
.m-panel.focus { border-color: color-mix(in srgb, var(--teal) 55%, var(--m-line)); box-shadow: 0 0 0 .2em rgba(18,168,157,.15); }
.p-tag.pink { background: rgba(236,72,153,.18); color: #be185d; } :global(.dark .p-tag.pink) { color: #f9a8d4; }
.bub { opacity: 0; transform: translateY(.6em) scale(.96); transition: opacity .35s, transform .35s; }
.bub.show { opacity: 1; transform: none; }
.b-r.short2 { width: 44%; height: 1.8em; }
.typing { display: flex; gap: .3em; padding: .55em .8em; width: max-content; border-radius: .9em .9em .9em .2em; background: var(--m-soft); opacity: 0; transition: opacity .3s; }
.typing.show { opacity: 1; }
.typing i { width: .45em; height: .45em; border-radius: 50%; background: var(--m-ink); opacity: .45; animation: bounce 1s ease-in-out infinite; }
.typing i:nth-child(2) { animation-delay: .15s; } .typing i:nth-child(3) { animation-delay: .3s; }
.toast .ok.pink { background: #f472b6; box-shadow: 0 0 0 4px rgba(244,114,182,.2); }
.toast .ok.amber { background: #fbbf24; box-shadow: 0 0 0 4px rgba(251,191,36,.2); }
.toast b.blue { color: #93c5fd; } .toast b.pink { color: #f9a8d4; } .toast b.amber { color: #fcd34d; }
.pop-enter-active, .pop-leave-active { transition: opacity .3s, transform .3s; }
.pop-enter-from { opacity: 0; transform: translateY(10px) scale(.96); }
.pop-leave-to { opacity: 0; transform: translateY(-8px) scale(.98); }
@keyframes bounce { 50% { transform: translateY(-.3em); opacity: .9; } }

/* ---------- sections ---------- */
.section { padding: 84px 0; }
.section.alt { background: var(--bg-alt); border-block: 1px solid var(--line); }
.eyebrow { font-size: 13px; font-weight: 700; letter-spacing: .1em; text-transform: uppercase; color: var(--vp-c-brand-1); }
h2 { margin-top: 10px; font-size: clamp(1.6rem, 5vw, 2.4rem); line-height: 1.15; letter-spacing: -0.02em; font-weight: 800; max-width: 22em; border: 0; padding: 0; }
.muted { color: var(--muted); }

.steps { list-style: none; padding: 0; margin-top: 40px; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 20px; counter-reset: s; position: relative; }
.step { position: relative; padding: 24px; border-radius: 18px; background: var(--card); border: 1px solid var(--line); box-shadow: 0 1px 2px rgba(0,0,0,.04); }
.step:not(:last-child)::after { content: ''; position: absolute; top: 46px; right: -21px; width: 22px; height: 2px; background: repeating-linear-gradient(90deg, var(--teal) 0 4px, transparent 4px 8px); }
.step-n { display: grid; place-items: center; width: 40px; height: 40px; border-radius: 12px; background: linear-gradient(135deg, #14b8a6, #6366f1); color: #fff; font-weight: 800; }
.step h3 { margin-top: 16px; font-size: 1.15rem; font-weight: 700; }
.step p { margin-top: 8px; color: var(--muted); font-size: .95rem; }

.features { margin-top: 40px; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 20px; }
.card { position: relative; display: flex; flex-direction: column; gap: 8px; padding: 24px; border-radius: 18px; background: var(--card); border: 1px solid var(--line); color: inherit; transition: transform .2s, border-color .2s, box-shadow .2s; }
.card:hover { transform: translateY(-3px); border-color: color-mix(in srgb, var(--teal) 60%, var(--line)); box-shadow: var(--shadow); }
.card h3 { margin-top: 8px; font-size: 1.1rem; font-weight: 700; }
.card p { color: var(--muted); font-size: .94rem; flex: 1; }
.more { margin-top: 6px; font-size: 14px; font-weight: 650; color: var(--vp-c-brand-1); }
.ficon { display: grid; place-items: center; width: 44px; height: 44px; border-radius: 12px; background: rgba(18, 168, 157, .14); color: var(--vp-c-brand-1); }
.ficon svg { width: 24px; height: 24px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.ficon.api, .ficon.sdk { background: rgba(99, 102, 241, .14); color: #5457d9; }
:global(.dark .ficon.api), :global(.dark .ficon.sdk) { color: #a5b4fc; }
.ficon.ext, .ficon.os { background: rgba(245, 158, 11, .16); color: #b45309; }
:global(.dark .ficon.ext), :global(.dark .ficon.os) { color: #fbbf24; }
.card.wick { grid-column: 1 / -1; flex-direction: row; align-items: center; justify-content: space-between; gap: 32px; background: linear-gradient(135deg, color-mix(in srgb, var(--teal) 12%, var(--card)), var(--card) 60%); }
.wick-copy { display: flex; flex-direction: column; gap: 8px; max-width: 34em; }
.wickic { background: linear-gradient(135deg, #14b8a6, #6366f1); color: #fff; }
.wick-flow { display: flex; align-items: center; gap: 10px; flex: none; }
.node { padding: 12px 16px; border-radius: 14px; background: var(--card); border: 1px solid var(--line); font-weight: 700; text-align: center; font-size: 14px; line-height: 1.3; box-shadow: 0 8px 20px -12px rgba(0,0,0,.4); }
.node small { font-weight: 500; color: var(--muted); font-size: 11px; }
.n2 { border-color: var(--teal); }
.edge { width: 28px; height: 2px; background: repeating-linear-gradient(90deg, var(--teal) 0 5px, transparent 5px 9px); background-size: 18px 2px; animation: dash 1s linear infinite; }

/* code */
.code-grid { display: grid; grid-template-columns: minmax(0, .9fr) minmax(0, 1.1fr); gap: 48px; align-items: center; }
.code-copy .muted { margin-top: 14px; }
.ticks { list-style: none; padding: 0; margin: 18px 0 24px; display: grid; gap: 8px; color: var(--text); font-size: .95rem; }
.ticks li { padding-left: 26px; position: relative; }
.ticks li::before { content: ''; position: absolute; left: 0; top: .35em; width: 14px; height: 14px; border-radius: 50%; background: rgba(18,168,157,.2); box-shadow: inset 0 0 0 4px var(--teal); }
.code-card { min-width: 0; border-radius: 16px; overflow: hidden; background: #0d1a20; border: 1px solid rgba(255,255,255,.1); box-shadow: var(--shadow); }
.code-tabs { display: flex; gap: 4px; padding: 10px 12px 0; background: #0a1418; border-bottom: 1px solid rgba(255,255,255,.08); }
.code-tabs button { padding: 8px 16px; border: 0; border-radius: 8px 8px 0 0; background: transparent; color: #8aa2ad; font: inherit; font-size: 13px; font-weight: 600; cursor: pointer; }
.code-tabs button.on { background: #0d1a20; color: #e8f1f4; box-shadow: inset 0 2px 0 var(--teal); }
.code-card :deep(pre) { margin: 0; padding: 20px; overflow-x: auto; font-size: 13px; line-height: 1.7; color: #d7e5ea; background: transparent; }
.code-card :deep(code) { font-size: inherit; background: none; color: inherit; padding: 0; white-space: pre; }
.code-card :deep(.c) { color: #6b8794; } .code-card :deep(.k) { color: #7dd3fc; } .code-card :deep(.s) { color: #fcd34d; } .code-card :deep(.p) { color: #5eead4; }

.band { display: flex; align-items: center; justify-content: space-between; gap: 24px; flex-wrap: wrap; padding: 40px; border-radius: 24px; color: #e8f1f4; position: relative; overflow: hidden; background: radial-gradient(600px 240px at 90% 0%, rgba(99,102,241,.5), transparent 70%), radial-gradient(500px 260px at 0% 100%, rgba(18,168,157,.55), transparent 70%), #10202a; border: 1px solid rgba(255,255,255,.1); }
.band h2 { margin: 0; color: #fff; }
.band p { margin-top: 8px; color: #b3c7cf; }
.band-btns { display: flex; flex-wrap: wrap; gap: 12px; }
.btn-ghost-on { color: #fff; border-color: rgba(255,255,255,.3); }
.btn-ghost-on:hover { border-color: #fff; }

.foot { border-top: 1px solid var(--line); padding: 48px 0 28px; background: var(--bg-alt); }
.foot-grid { display: grid; grid-template-columns: 1.6fr repeat(3, 1fr); gap: 32px; }
.foot-brand { display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
.foot-brand img { display: block; }
.foot-brand p { color: var(--muted); font-size: .9rem; max-width: 22em; }
.foot nav { display: flex; flex-direction: column; gap: 8px; }
.foot h4 { font-size: 13px; text-transform: uppercase; letter-spacing: .08em; color: var(--muted); margin-bottom: 4px; }
.foot nav a { color: var(--text); font-size: .94rem; }
.foot nav a:hover { color: var(--vp-c-brand-1); }
.foot-note { margin-top: 32px; font-size: 13px; color: var(--muted); }

/* ---------- motion ---------- */
@keyframes drift { to { transform: translate(-60px, 40px) scale(1.08); } }
@keyframes float { 50% { transform: translateY(-8px); } }
@keyframes ping { 50% { transform: scale(1.25); } }
@keyframes blink { 50% { opacity: 0; } }
@keyframes grow { from { transform: scaleY(0.1); } }
@keyframes dash { to { background-position: 18px 0; } }
@media (prefers-reduced-motion: reduce) {
  .dp *, .dp *::before, .dp *::after { animation: none !important; transition: none !important; }
  .mock { transform: none; }
}

/* ---------- responsive ---------- */
@media (max-width: 960px) {
  .hero { padding: 48px 0 64px; }
  .hero-inner { grid-template-columns: minmax(0, 1fr); gap: 40px; }
  .mock { transform: none; }
  .steps, .features { grid-template-columns: minmax(0, 1fr); }
  .step:not(:last-child)::after { display: none; }
  .card.wick { flex-direction: column; align-items: flex-start; }
  .code-grid { grid-template-columns: minmax(0, 1fr); gap: 32px; }
  .foot-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .foot-brand { grid-column: 1 / -1; }
}
@media (min-width: 641px) and (max-width: 960px) {
  .features { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@media (max-width: 640px) {
  .wrap { padding: 0 20px; }
  .section { padding: 56px 0; }
  .cta .btn-primary, .cta .btn-ghost { flex: 1 1 100%; }
  .btn-link { margin: 0 auto; }
  .wick-flow { flex-direction: column; align-items: stretch; width: 100%; }
  .wick-flow .edge { width: 2px; height: 20px; align-self: center; background: repeating-linear-gradient(180deg, var(--teal) 0 5px, transparent 5px 9px); animation: none; }
  .band { padding: 28px 22px; }
  .band-btns .btn { flex: 1 1 100%; }
  .m-dock { width: 4em; } .d { width: 2.8em; height: 2.8em; }
  .t2 { display: none; }
  .t1 { right: 0; }
  .mock-wrap { padding-bottom: 20px; }
  .m-body { min-height: 24em; }
}
</style>
