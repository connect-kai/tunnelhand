// Interactive design preview. Everything here is simulated: no tunnel, key or command is touched.
import { html, render } from "./preact.js";
import { ICONS } from "./icons.js";

const I = (name, cls = "") => html`<svg class=${"i " + cls} viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML=${{ __html: ICONS[name] }} />`;
const copy = (o) => JSON.parse(JSON.stringify(o));
const now = () => new Date().toTimeString().slice(0, 5);

// ---- sample data ----
const T = (o) => ({ keyId: "k1", type: "command", cmd: "", args: "", env: [], url: "", ws: "", org: "", on: true, state: "connected", since: "3 h 12 min", issue: null,
  events: [["09:12", "Reconnected in 3 s after this Mac woke up"], ["Yesterday", "Reconnected in 6 s after the network changed"], ["Yesterday", "Connected"]], ...o });
const SAMPLE = () => [
  T({ id: "a", name: "Project files", tid: "tunnel_68c1f0a94be27d35", alias: "project-files", cmd: "npx", args: "-y @modelcontextprotocol/server-filesystem ~/Projects" }),
  T({ id: "b", name: "Home database", tid: "tunnel_68c2a7715e0c9b48", alias: "home-database", cmd: "uvx", args: "postgres-mcp --access-mode=restricted", env: [{ n: "DATABASE_URI", v: "postgres://…", s: true }], since: "3 h 12 min" }),
  T({ id: "c", name: "Issue tracker", tid: "tunnel_68c40d3ab1f86e92", alias: "issue-tracker", type: "http", url: "http://127.0.0.1:8931/mcp", since: "41 min" }),
  T({ id: "d", name: "Scratch notes", tid: "tunnel_68c5e6620f7a1cd3", alias: "scratch-notes", cmd: "notes-mcp", args: "serve --stdio", on: false, broken: NOCMD, state: "disconnected" }),
];
const KEYS = () => [{ id: "k1", name: "This Mac", tail: "h7Qk" }, { id: "k2", name: "Work", tail: "9dXa" }];
const BADKEY = { title: "OpenAI refused the runtime key", note: "It may have been revoked. Choose another key to connect again.", step: 1, said: "Refused the key", fix: "key" };
const NOCMD = { title: "The MCP server didn’t start", note: "The command “notes-mcp” wasn’t found on this Mac.", step: 2, said: "Didn’t start", fix: "setup" };

const S = { theme: "light", accent: "sun", scene: "everyday", panel: true, page: null, menu: null, ask: null, win: null, sel: "a", tab: "setup", draft: null, adv: false, logf: "all", toast: null,
  tunnels: SAMPLE(), keys: KEYS(), login: true, notify: true, updates: true, add: null, client: "0.0.23", offline: false };
const set = (o) => { Object.assign(S, o); paint(); };
const later = (ms, fn) => { const s = S.run; setTimeout(() => s === S.run && (fn(), paint()), ms); };
const by = (id) => S.tunnels.find((t) => t.id === id);
let toastTimer;
const say = (toast) => { clearTimeout(toastTimer); toastTimer = setTimeout(() => set({ toast: null }), 2200); set({ toast }); };

// ---- behaviour ----
function connect(t, how = "connecting") {
  Object.assign(t, { on: true, state: S.offline ? "reconnecting" : how, issue: null });
  const go = (t.go = {});
  if (!S.offline) later(1500, () => {
    if (t.go !== go || !t.on) return;
    if (t.broken) Object.assign(t, { state: "failed", issue: t.broken });
    else { Object.assign(t, { state: "connected", since: "a moment" }); t.events.unshift([now(), how === "connecting" ? "Connected" : "Reconnected in 2 s"]); }
  });
  paint();
}
function disconnect(t) { Object.assign(t, { on: false, state: "disconnected", issue: null, go: {} }); t.events.unshift([now(), "Disconnected by you"]); paint(); }
const flip = (t) => (t.on ? disconnect(t) : connect(t));
function openSettings(sel, tab = "setup") { set({ win: "settings", sel, tab, draft: by(sel) ? copy(by(sel)) : null, menu: null, ask: null, add: null }); }
function openAdd(step) { set({ win: S.win, menu: null, panel: false, add: { step, first: step === "hello", name: "", tid: "", keyId: S.keys[0]?.id || "new", key: "", type: "command", cmd: "", args: "", env: [], url: "", prog: 0, at: 0, pick: true } }); }

const SCENES = {
  everyday: ["Everyday", () => ({})],
  failed: ["Needs attention", () => { const t = SAMPLE(); Object.assign(t[1], { state: "failed", issue: BADKEY, broken: BADKEY }); return { tunnels: t }; }],
  wake: ["Waking up", () => { const t = SAMPLE(); t.forEach((x) => x.on && (x.state = "reconnecting")); return { tunnels: t }; }],
  offline: ["Offline", () => { const t = SAMPLE(); t.forEach((x) => x.on && (x.state = "reconnecting")); return { tunnels: t, offline: true }; }],
  first: ["First time", () => ({ tunnels: [], keys: [], client: null })],
  found: ["Already set up", () => ({ tunnels: [], keys: [], client: "0.0.23", existing: true })],
};
function scene(k) {
  S.run = {};
  Object.assign(S, { panel: true, page: null, menu: null, ask: null, win: null, add: null, draft: null, sel: "a", tab: "setup", tunnels: SAMPLE(), keys: KEYS(), client: "0.0.23", offline: false, existing: false, scene: k }, SCENES[k][1]());
  if (k === "wake") S.tunnels.filter((t) => t.on).forEach((t, i) => later(1800 + i * 900, () => { if (t.on) { Object.assign(t, { state: "connected", since: "a moment" }); t.events.unshift([now(), "Reconnected after this Mac woke up"]); } }));
  paint();
}

// ---- marks: a tunnel mouth, seen from the front ----
const Tray = ({ state }) => html`<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  ${state === "disconnected" ? html`<path d="M2.25 14.5V9a6.75 6.75 0 0 1 13.5 0v5.5Z"/><path d="M6.25 14.5V9.6a2.75 2.75 0 0 1 5.5 0v4.9"/>`
  : html`<path fill="currentColor" stroke="none" fill-rule="evenodd" d="M1.5 15.25V9a7.5 7.5 0 0 1 15 0v6.25h-4.25V9.6a3.25 3.25 0 0 0-6.5 0v5.65Z"/>
    ${state === "connected" ? "" : state === "failed" ? html`<path d="M9 9v3M9 14.6v.01"/>` : html`<path d="M9 14.4v.01M9 11.2v.01" stroke-width="1.9"/>`}`}</svg>`;
export const AppIcon = () => { const ink = S.accent === "ink"; const c = ink ? ["#4a5052", "#25292a", "#5b6264", "#8d9496", "#f7f6f2"] : ["#ffd15e", "#f5aa05", "#c9780f", "#763911", "#fff6df"];
  return html`<svg class="appicon" viewBox="0 0 64 64" aria-hidden="true"><defs><linearGradient id="ai" x2="0" y2="1"><stop stop-color=${c[0]}/><stop offset="1" stop-color=${c[1]}/></linearGradient></defs>
  <rect x="2" y="2" width="60" height="60" rx="14" fill="url(#ai)"/><rect x="2.5" y="2.5" width="59" height="59" rx="13.5" fill="none" stroke="#fff" stroke-opacity=".35"/>
  <path d="M13 49V32a19 19 0 0 1 38 0v17Z" fill=${c[2]}/><path d="M19 49V33.500a13 13 0 0 1 26 0V49Z" fill=${c[3]}/><path d="M26 49V36a6 6 0 0 1 12 0v13Z" fill=${c[4]}/></svg>`; };

// ---- controls ----
const Switch = ({ on, act, label }) => html`<button class="sw" role="switch" aria-checked=${!!on} aria-label=${label} onClick=${(e) => { e.stopPropagation(); act(); }}/>`;
const Btn = (p) => html`<button class=${"b " + (p.k || "gl")} disabled=${p.off} onClick=${p.act}>${p.i && I(p.i)}${p.children}</button>`;
const Well = ({ v, of, act, label }) => html`<div class="well" role="radiogroup" aria-label=${label}>${of.map(([k, n]) => html`<button role="radio" aria-checked=${v === k} onClick=${() => act(k)}>${n}</button>`)}</div>`;
const WORD = { connected: "Connected", connecting: "Connecting", reconnecting: "Reconnecting", disconnected: "Disconnected", failed: "Failed" };
const Chip = ({ s, children }) => html`<span class=${"chip " + s}><span class="dot"/>${children || WORD[s]}</span>`;
const line = (t) => t.state === "connected" ? `Connected for ${t.since}` : t.state === "reconnecting" && S.offline ? "Waiting for the network" : t.state === "failed" ? t.issue.title : WORD[t.state] + (t.state.endsWith("ing") ? "…" : "");
const Link = ({ to, children }) => html`<button class="lk" onClick=${() => say(`Opens ${to}`)}>${children}${I("external-link")}</button>`;
const Field = ({ v, act, ...p }) => html`<input class=${"f " + (p.mono ? "mono" : "")} value=${v} spellcheck="false" autocomplete="off" onInput=${(e) => act(e.target.value)} ...${p}/>`;
const Select = ({ id, v, of, act, label }) => html`<div class="sel"><button class="f" aria-haspopup="menu" aria-label=${label} aria-expanded=${S.menu === id} onClick=${(e) => { e.stopPropagation(); set({ menu: S.menu === id ? null : id }); }}>
  <span class="g cut">${of.find((o) => o[0] === v)?.[1]}</span>${I("chevron-down")}</button>
  ${S.menu === id && html`<div class="menu" role="menu" style="left:0;right:0;top:40px">${of.map(([k, n]) => html`<button role="menuitem" onClick=${() => { S.menu = null; act(k); }}><span class="g cut">${n}</span>${k === v && I("check")}</button>`)}</div>`}</div>`;
const Strip = ({ i = "triangle-alert", bad, title, note, children }) => html`<div class=${"strip " + (bad ? "bad" : "")} role="status">${i && I(i)}<div class="g"><b>${title}</b><div class="n">${note}</div>${children && html`<div class="acts">${children}</div>`}</div></div>`;
const copyId = (t) => { navigator.clipboard?.writeText(t.tid).catch(() => {}); say("Tunnel ID copied"); };

const CHECK = ["Tunnel client", "OpenAI", "MCP server"], GOOD = ["Running", "Tunnel accepted", "Answering"], DOING = ["Starting…", "Connecting…", "Waiting for an answer…"];
const MARK = { yes: "circle-check", no: "circle-x", wait: "circle-dashed", spin: "loader-circle" };
const Check = ({ s, i, said }) => html`<div class="check">${I(MARK[s], s)}<span class="g">${CHECK[i]}</span><span style="color:var(--mut)">${said || (s === "yes" ? GOOD[i] : s === "spin" ? DOING[i] : "–")}</span></div>`;
function Checks({ t }) {
  return CHECK.map((_, i) => {
    if (t.state === "connected") return html`<${Check} s="yes" i=${i}/>`;
    if (t.state === "disconnected") return html`<${Check} s="wait" i=${i} said=${i === 0 ? "Not running" : null}/>`;
    if (t.state === "failed") return html`<${Check} s=${i < t.issue.step ? "yes" : i === t.issue.step ? "no" : "wait"} i=${i} said=${i === t.issue.step ? t.issue.said : null}/>`;
    if (S.offline) return html`<${Check} s=${["yes", "spin", "wait"][i]} i=${i} said=${i === 1 ? "Waiting for the network" : null}/>`;
    return html`<${Check} s=${["yes", "spin", "wait"][i]} i=${i}/>`;
  });
}

// ---- menu bar panel ----
function overall() {
  const on = S.tunnels.filter((t) => t.on), f = on.filter((t) => t.state === "failed").length;
  if (!on.length) return ["disconnected", S.tunnels.length ? "All off" : "Off"];
  if (f) return ["failed", `${f} failed`];
  if (on.some((t) => t.state !== "connected")) return [on.some((t) => t.state === "reconnecting") ? "reconnecting" : "connecting", S.offline ? "Offline" : null];
  return ["connected", `${on.length} connected`];
}
function Panel() {
  if (!S.tunnels.length) return html`<div id="panel" style="padding:18px"><div class="t">${S.existing ? "Tunnels found on this Mac" : "No tunnels yet"}</div>
    <div class="n" style="font-size:13.5px;line-height:20px;margin:4px 0 16px">${S.existing ? "One is already running. Bring it in and it stays connected from here." : "A tunnel lets ChatGPT use an MCP server on this Mac, without opening it to the internet."}</div>
    <${Btn} k="su lg" act=${() => openAdd("hello")}>${S.existing ? "Bring it in" : "Set up a tunnel"}<//><div style="height:6px"/><${Btn} k="q lg" act=${() => say("Quits Tunnelhand")}>Quit Tunnelhand<//></div>`;
  const t = by(S.page);
  if (t) return html`<div id="panel"><div class="r ph"><button class="ib" aria-label="Back" onClick=${() => set({ page: null, ask: null })}>${I("chevron-left")}</button><span class="t g cut">${t.name}</span><${Chip} s=${t.state}/></div>
    ${t.issue && html`<div style="padding:8px 0"><${Strip} bad title=${t.issue.title} note=${t.issue.note}><${Btn} act=${() => openSettings(t.id)}>${t.issue.fix === "key" ? "Choose a key" : "Check the command"}<//><${Btn} k="q" act=${() => connect(t)}>Try again<//><//></div>`}
    <div style="padding:6px 0 8px"><${Checks} t=${t}/></div>
    <div class="row"><span class="g">Keep connected</span><${Switch} on=${t.on} label="Keep connected" act=${() => flip(t)}/></div>
    <div class="row h"><button class="hit" aria-label="Copy tunnel ID" onClick=${() => copyId(t)}/><span class="g">Tunnel ID</span><span class="val cut mono">${t.tid.slice(0, 11)}…${t.tid.slice(-4)}</span>${I("copy")}</div>
    <div class="row h"><button class="hit" aria-label="Recent log" onClick=${() => openSettings(t.id, "logs")}/><span class="g">Recent log</span>${I("chevron-right")}</div>
    <div class="hr" style="margin-top:6px"/><div class="r" style="gap:4px;padding-top:8px;margin:0 -8px"><${Btn} k="q" i="refresh-cw" off=${!t.on} act=${() => connect(t, "reconnecting")}>Reconnect<//><span class="g"/><${Btn} k="q" i="sliders-horizontal" act=${() => openSettings(t.id)}>Edit<//></div></div>`;
  const [s, word] = overall(), bad = S.tunnels.find((x) => x.state === "failed");
  return html`<div id="panel"><div class="r ph"><span class="t g">Tunnels</span><${Chip} s=${s}>${word}<//>
    <button class="ib" aria-label="More" aria-expanded=${S.menu === "more"} onClick=${(e) => { e.stopPropagation(); set({ menu: S.menu === "more" ? null : "more" }); }}>${I("ellipsis-vertical")}</button></div>
    ${S.menu === "more" && html`<div class="menu" role="menu" style="right:10px;top:50px"><button role="menuitem" onClick=${() => { S.tunnels.forEach((x) => x.on && connect(x, "reconnecting")); set({ menu: null }); }}>Reconnect all</button><button role="menuitem" onClick=${() => { S.tunnels.forEach((x) => x.on && disconnect(x)); set({ menu: null }); }}>Disconnect all</button><hr/><button role="menuitem" onClick=${() => { S.menu = null; say("Tunnelhand is up to date"); }}>Check for updates…</button><button role="menuitem" onClick=${() => { S.menu = null; say("Quits Tunnelhand and disconnects its tunnels"); }}>Quit Tunnelhand</button></div>`}
    ${bad && html`<div style="padding:8px 0 6px"><${Strip} bad title=${`${bad.name} can’t connect`} note=${bad.issue.title + "."}><${Btn} act=${() => openSettings(bad.id)}>${bad.issue.fix === "key" ? "Choose a key" : "Check the command"}<//><${Btn} k="q" act=${() => set({ page: bad.id })}>Details<//><//></div>`}
    ${S.offline && html`<div style="padding:8px 0 6px"><${Strip} i="globe" title="This Mac is offline" note="Tunnels reconnect when the network is back."/></div>`}
    <div style="padding:4px 0 6px">${S.tunnels.map((x) => html`<div class="row h tun" key=${x.id}><button class="hit" aria-label=${x.name + ", details"} onClick=${() => set({ page: x.id, menu: null })}/>
      <div class="g"><div class="cut">${x.name}</div><div class="n st"><span class=${"dot " + x.state}/><span class="cut">${line(x)}</span></div></div><span class="go">${I("chevron-right")}</span><${Switch} on=${x.on} label=${"Connect " + x.name} act=${() => flip(x)}/></div>`)}</div>
    <div class="hr"/><div class="r" style="padding-top:6px"><button class="row h" style="flex:1;width:auto;margin-right:4px" onClick=${() => openAdd("tunnel")}>${I("plus")}<span>Add a tunnel</span></button><button class="ib" style="width:44px;height:44px;border-radius:10px;margin-right:-10px" title="Settings  ⌘," aria-label="Settings" onClick=${() => openSettings("general")}>${I("settings")}</button></div></div>`;
}

// ---- shared by the settings window and the add window ----
const keyChoices = () => [...S.keys.map((k) => [k.id, `${k.name}  ••••${k.tail}`]), ["new", "Add a new key…"]];
const Env = ({ d, ch }) => html`${d.env.map((e, i) => html`<div class="env"><${Field} mono v=${e.n} placeholder="NAME" aria-label="Variable name" act=${(v) => { e.n = v; ch(); }}/><${Field} mono v=${e.v} type=${e.s ? "password" : "text"} placeholder="Value" aria-label="Variable value" act=${(v) => { e.v = v; ch(); }}/>
  <button class="ib" title=${e.s ? "Hidden, kept in Keychain" : "Hide and keep in Keychain"} aria-label="Keep in Keychain" aria-pressed=${e.s} style=${e.s ? "color:var(--pick)" : "color:var(--faint)"} onClick=${() => { e.s = !e.s; ch(); }}>${I("lock")}</button><button class="ib" aria-label="Remove variable" onClick=${() => { d.env.splice(i, 1); ch(); }}>${I("x")}</button></div>`)}
  <${Btn} k="q" i="plus" act=${() => { d.env.push({ n: "", v: "", s: true }); ch(); }}>Add a variable<//>`;
const Server = ({ d, ch }) => html`<div class="fr"><span class="lab">MCP server</span><${Well} label="MCP server" v=${d.type} of=${[["command", "Command"], ["http", "Web address"]]} act=${(v) => { d.type = v; ch(); }}/></div>
  ${d.type === "http" ? html`<div class="fr"><label>Address</label><div><${Field} mono v=${d.url} placeholder="http://127.0.0.1:8000/mcp" aria-label="Address" act=${(v) => { d.url = v; ch(); }}/><div class="n">A server that is already running on this Mac or your network.</div></div></div>`
  : html`<div class="fr"><label>Command</label><${Field} mono v=${d.cmd} placeholder="npx" aria-label="Command" act=${(v) => { d.cmd = v; ch(); }}/></div>
  <div class="fr"><label>Arguments</label><${Field} mono v=${d.args} placeholder="-y my-mcp-server --stdio" aria-label="Arguments" act=${(v) => { d.args = v; ch(); }}/></div>
  <div class="fr"><span class="lab">Environment</span><div><${Env} d=${d} ch=${ch}/></div></div>`}`;
const Key = ({ d, ch, id }) => html`<div class="fr"><label>Runtime key</label><div>${S.keys.length > 0 && html`<${Select} id=${id} label="Runtime key" v=${d.keyId} of=${keyChoices()} act=${(v) => { d.keyId = v; ch(); }}/>`}
  ${d.keyId === "new" && html`<div style=${S.keys.length ? "margin-top:8px" : ""}><${Field} mono type="password" v=${d.key || ""} placeholder="sk-…" aria-label="New runtime key" act=${(v) => { d.key = v; ch(); }}/></div>`}
  <div class="n">Kept in Keychain. ${d.keyId === "new" && html`<${Link} to="platform.openai.com, API keys">Create a key<//>`}</div></div></div>`;
const keep = (d) => { if (d.keyId === "new" && d.key) { const id = "k" + Date.now(); S.keys.push({ id, name: d.name || "New key", tail: d.key.slice(-4) }); d.keyId = id; } delete d.key; };

// ---- settings window ----
const LOG = (t) => [["09:12:04", "Woke from sleep, checking the tunnel"], ["09:12:05", "Connecting to api.openai.com"], ["09:12:07", "Tunnel ready"], ["09:12:07", t.type === "http" ? `Forwarding to ${t.url}` : `Started ${t.cmd} ${t.args}`], ["09:12:08", "MCP server answered initialize"],
  ["09:31:40", "tools/list, 14 tools, 38 ms"], ["09:31:52", "tools/call, 212 ms"], ["10:04:18", "tools/call, 1.4 s"], ["10:04:19", "Slow answer from the MCP server", 1], ["11:20:33", "tools/call, 180 ms"],
  ...(t.issue ? [["11:52:10", "401 from the tunnel service", 1], ["11:52:10", t.issue.title, 1]] : [])];
function Tunnel() {
  const t = by(S.sel), d = S.draft, ch = () => paint();
  const strip = (x) => JSON.stringify(["name", "tid", "keyId", "type", "cmd", "args", "env", "url", "ws", "org", "alias", "key"].map((k) => x[k] || ""));
  const dirty = strip(t) !== strip(d), twin = S.tunnels.find((x) => x.id !== t.id && x.tid === d.tid.trim());
  const save = () => { const re = d.keyId !== t.keyId; keep(d); for (const k of ["name", "tid", "keyId", "type", "cmd", "args", "env", "url", "ws", "org", "alias"]) t[k] = copy(d[k]); if (re || t.broken === NOCMD) t.broken = null; S.draft = copy(t); if (t.on) connect(t); else paint(); };
  const F = (k, label, note, ph) => html`<div class="fr"><label>${label}</label><div><${Field} mono=${k !== "name"} v=${d[k]} placeholder=${ph} aria-label=${label} act=${(v) => { d[k] = v; ch(); }}/>${note && html`<div class="n">${note}</div>`}</div></div>`;
  return html`<div id="main"><div class="r mh"><span class="t cut">${t.name}</span><${Chip} s=${t.state}/><span class="g"/><span class="n">Keep connected</span><${Switch} on=${t.on} label="Keep connected" act=${() => flip(t)}/></div>
    <div style="padding:0 28px 14px"><${Well} label="Section" v=${S.tab} of=${[["setup", "Setup"], ["health", "Health"], ["logs", "Log"]]} act=${(tab) => set({ tab, menu: null })}/></div>
    <div class="scroll" key=${t.id + S.tab}>
    ${S.tab === "setup" && html`${t.issue && html`<div style="padding-bottom:14px"><${Strip} bad title=${t.issue.title} note=${t.issue.note}/></div>`}
      ${F("name", "Name")}${F("tid", "Tunnel ID", twin ? html`<span class="no">${twin.name} already uses this tunnel. Each tunnel serves one MCP server.</span>` : null, "tunnel_…")}
      <${Key} d=${d} ch=${ch} id="key"/><${Server} d=${d} ch=${ch}/>
      <button class="disc" aria-expanded=${S.adv} onClick=${() => set({ adv: !S.adv })}>${I("chevron-right")}Advanced settings</button>
      ${S.adv && html`${F("ws", "Workspace ID", "Only if your key can reach more than one ChatGPT workspace.", "Optional")}${F("org", "Organisation ID", null, "Optional")}${F("alias", "Runtime alias", "The name the tunnel client uses for this connection.")}`}
      <div class="hr" style="margin:10px 0 8px"/>
      ${S.ask === "remove" ? html`<${Strip} i=${null} title=${`Remove ${t.name}?`} note="It disconnects now. The tunnel itself stays in your OpenAI account."><${Btn} k="da" act=${() => { S.tunnels = S.tunnels.filter((x) => x !== t); S.page = null; S.tunnels[0] ? openSettings(S.tunnels[0].id) : openSettings("general"); }}>Remove<//><${Btn} act=${() => set({ ask: null })}>Cancel<//><//>`
      : html`<div style="margin-left:-11px"><${Btn} k="q red" act=${() => set({ ask: "remove" })}>Remove tunnel…<//></div>`}`}
    ${S.tab === "health" && html`${t.issue && html`<div style="padding-bottom:10px"><${Strip} bad title=${t.issue.title} note=${t.issue.note}><${Btn} act=${() => set({ tab: "setup" })}>${t.issue.fix === "key" ? "Choose a key" : "Check the command"}<//><//></div>`}
      <${Checks} t=${t}/>
      <div class="r" style="gap:8px;padding:10px 0 6px"><${Btn} i="refresh-cw" off=${!t.on} act=${() => connect(t, "reconnecting")}>Reconnect<//><${Btn} k="q" i="copy" act=${() => say("Report copied, without keys")}>Copy a report<//></div>
      <span class="l sect">Recent events</span>${t.events.slice(0, 6).map(([a, b]) => html`<div class="ev"><time>${a}</time><span>${b}</span></div>`)}`}
    ${S.tab === "logs" && html`<div class="r" style="gap:8px;padding-bottom:12px"><div style="width:180px"><${Well} label="Show" v=${S.logf} of=${[["all", "All"], ["bad", "Problems"]]} act=${(logf) => set({ logf })}/></div><span class="g"/><${Btn} k="q" i="copy" act=${() => say("Log copied")}>Copy<//><${Btn} k="q" i="folder-open" act=${() => say("Shows the log in Finder")}>Show in Finder<//></div>
      <div class="log mono" tabindex="0">${LOG(t).filter((l) => S.logf === "all" || l[2]).map(([a, b, e]) => html`<div class=${e ? "e" : ""}><time>${a}</time><span>${b}</span></div>`)}</div>`}
    </div>
    ${S.tab === "setup" && dirty && html`<div class="save"><span class="n g">${t.on ? "Saving reconnects this tunnel." : ""}</span><${Btn} k="q m" act=${() => set({ draft: copy(t) })}>Discard<//><${Btn} k="su m" off=${!!twin || !d.name.trim() || !d.tid.trim()} act=${save}>${t.on ? "Save and reconnect" : "Save"}<//></div>`}</div>`;
}
const SRow = ({ a, b, children }) => html`<div class="sr"><div class="g"><div>${a}</div>${b && html`<div class="n">${b}</div>`}</div>${children}</div>`;
const Page = ({ title, children }) => html`<div id="main"><div class="r mh"><span class="t">${title}</span></div><div class="scroll">${children}</div></div>`;
const General = () => html`<${Page} title="General">
  <${SRow} a="Open at login" b="Your tunnels connect again when you sign in."><${Switch} on=${S.login} label="Open at login" act=${() => set({ login: !S.login })}/><//>
  <${SRow} a="Tell me when a tunnel fails" b="Only when it can’t reconnect by itself."><${Switch} on=${S.notify} label="Tell me when a tunnel fails" act=${() => set({ notify: !S.notify })}/><//>
  <${SRow} a="Appearance"><div style="width:250px"><${Well} label="Appearance" v=${S.look || "auto"} of=${[["auto", "Automatic"], ["light", "Light"], ["dark", "Dark"]]} act=${(look) => set({ look, theme: look === "auto" ? S.theme : look })}/></div><//>
  <span class="l sect">Updates</span>
  <${SRow} a="Update automatically" b="Tunnelhand 1.0.0, checked today."><${Btn} act=${() => say("Tunnelhand is up to date")}>Check now<//><${Switch} on=${S.updates} label="Update automatically" act=${() => set({ updates: !S.updates })}/><//>
  <span class="l sect">Tunnel client</span>
  <${SRow} a=${"Version " + (S.client || "0.0.23")} b=${html`<span class="mono">/opt/homebrew/bin/tunnel-client</span>`}><${Btn} act=${() => say("Chooses another copy of the tunnel client")}>Choose…<//><//>
  <${SRow} a="Tunnels started elsewhere" b="Looks for tunnels already running on this Mac."><${Btn} act=${() => say("No other tunnels found")}>Look now<//><//><//>`;
const Keys = () => html`<${Page} title="Runtime keys"><div class="n" style="margin-bottom:8px">Kept in Keychain on this Mac. A tunnel uses a key to sign in to OpenAI.</div>
  ${S.keys.map((k) => { const n = S.tunnels.filter((t) => t.keyId === k.id).length; return S.ask === k.id ? html`<div style="padding:6px 0"><${Strip} i=${null} title=${`Remove ${k.name}?`} note="It is deleted from Keychain."><${Btn} k="da" act=${() => set({ keys: S.keys.filter((x) => x !== k), ask: null })}>Remove<//><${Btn} act=${() => set({ ask: null })}>Cancel<//><//></div>`
    : html`<${SRow} a=${k.name} b=${html`<span class="mono">••••${k.tail}</span> · ${n ? `used by ${n} tunnel${n > 1 ? "s" : ""}` : "not used"}`}><${Btn} act=${() => say("Asks for the new key, then reconnects its tunnels")}>Replace…<//><button class="ib" disabled=${n > 0} style=${n ? "opacity:.35" : ""} title=${n ? "In use" : "Remove"} aria-label="Remove key" onClick=${() => set({ ask: k.id })}>${I("trash-2")}</button><//>`; })}
  <div style="margin:8px 0 0 -11px"><${Btn} k="q" i="plus" act=${() => say("Asks for a name and a key")}>Add a key<//></div><//>`;
const Settings = () => html`<div id="settings" class="win" role="dialog" aria-label="Settings"><div class="lights"><button aria-label="Close" onClick=${() => set({ win: null })}/><button tabindex="-1" aria-hidden="true"/><button tabindex="-1" aria-hidden="true"/></div>
  <nav id="side"><span class="l">Tunnels</span>${S.tunnels.map((t) => html`<button class="si" aria-current=${S.sel === t.id} onClick=${() => openSettings(t.id, S.tab)}><span class="dw"><span class=${"dot " + t.state}/></span><span class="cut">${t.name}</span></button>`)}
    <button class="si" onClick=${() => openAdd("tunnel")}><span class="dw">${I("plus")}</span>Add a tunnel</button><span class="g"/>
    <button class="si" aria-current=${S.sel === "keys"} onClick=${() => openSettings("keys")}>${I("key-round")}Runtime keys</button><button class="si" aria-current=${S.sel === "general"} onClick=${() => openSettings("general")}>${I("settings")}General</button></nav>
  ${by(S.sel) ? html`<${Tunnel}/>` : S.sel === "keys" ? html`<${Keys}/>` : html`<${General}/>`}</div>`;

// ---- add a tunnel, and the first run ----
function Add() {
  const a = S.add, ch = () => paint(), go = (step) => { a.step = step; paint(); };
  const twin = S.tunnels.find((x) => x.tid === a.tid.trim());
  const Head = ({ t, n }) => html`<div class="head"><div class="t big">${t}</div><div class="n">${n}</div></div>`;
  const start = () => { a.at = 0; go("connect"); [900, 1900, 3000].forEach((ms, i) => later(ms, () => { a.at = i + 1; if (i === 2) { keep(a); const id = "n" + Date.now(); S.tunnels.push(T({ ...copy(a), id, tid: a.tid.trim(), alias: a.name.toLowerCase().replace(/[^a-z0-9]+/g, "-"), since: "a moment", events: [[now(), "Connected"]] })); a.id = id; a.step = "done"; } })); };
  const close = () => set({ add: null, panel: !!S.tunnels.length || a.first });
  const body = {
    hello: () => S.existing ? html`<${AppIcon}/><${Head} t="Bring in your tunnel" n="Tunnelhand found the tunnel client and one tunnel on this Mac."/>
        <div class="row h" style="min-height:56px"><button class="hit" aria-label="Bring in local-files" onClick=${() => { a.pick = !a.pick; ch(); }}/><span class="ck" role="checkbox" aria-checked=${a.pick}>${a.pick && I("check")}</span><div class="g"><div>local-files</div><div class="n st"><span class="dot connected"/>Running, tunnel_…c9d2</div></div></div>
        ${a.pick && html`<div style="height:10px"/><${Key} d=${a} ch=${ch} id="akey"/><div class="n" style="margin:-4px 0 0 104px">Needed once, to reconnect it later.</div>`}
        <div class="foot"><${Btn} k="q m" act=${() => go("tunnel")}>Start fresh<//><${Btn} k="su m" off=${!a.pick || (a.key || "").length < 4} act=${() => { a.name = "local-files"; keep(a); S.tunnels.push(T({ id: "x", name: "local-files", alias: "local-files", tid: "tunnel_68b7aa10e4f3c9d2", keyId: a.keyId, cmd: "files-mcp", args: "--stdio", since: "2 days", events: [[now(), "Brought in, without restarting it"]] })); set({ add: null, panel: true, existing: false }); }}>Bring it in<//></div>`
      : html`<${AppIcon}/><${Head} t="Welcome to Tunnelhand" n="It keeps the MCP servers on this Mac connected to ChatGPT, using OpenAI’s own tunnel client."/>
        ${a.prog ? html`<div class="prog"><i style=${`width:${a.prog}%`}/></div><div class="n" style="text-align:center">Getting the tunnel client from OpenAI…</div>`
        : html`<${Btn} k="su lg" act=${() => { a.prog = 8; ch(); [30, 55, 80, 100].forEach((p, i) => later(300 * (i + 1), () => { a.prog = p; })); later(1600, () => { S.client = "0.0.23"; a.step = "tunnel"; }); }}>Get started<//><div class="n" style="text-align:center;margin-top:12px">Downloads the tunnel client, about 30 MB.</div>`}`,
    tunnel: () => html`<${Head} t="Add a tunnel" n=${html`Create one at OpenAI, then paste its ID here. <${Link} to="platform.openai.com, Tunnels">Open tunnels<//>`}/>
      <div class="fr"><label>Name</label><${Field} v=${a.name} placeholder="Project files" aria-label="Name" act=${(v) => { a.name = v; ch(); }}/></div>
      <div class="fr"><label>Tunnel ID</label><div><${Field} mono v=${a.tid} placeholder="tunnel_…" aria-label="Tunnel ID" act=${(v) => { a.tid = v; ch(); }}/>${twin && html`<div class="n no">${twin.name} already uses this tunnel.</div>`}</div></div><${Key} d=${a} ch=${ch} id="akey"/>
      <div class="foot"><${Btn} k="q m" act=${close}>Cancel<//><${Btn} k="su m" off=${!a.name.trim() || !/^tunnel_\w{3,}/.test(a.tid.trim()) || twin || (a.keyId === "new" && (a.key || "").length < 4)} act=${() => go("server")}>Continue<//></div>`,
    server: () => html`<${Head} t="Choose the MCP server" n=${`What should ${a.name} connect to?`}/><${Server} d=${a} ch=${ch}/>
      <div class="foot"><${Btn} k="q m" act=${() => go("tunnel")}>Back<//><${Btn} k="su m" off=${a.type === "http" ? !/^https?:\/\/.+/.test(a.url) : !a.cmd.trim()} act=${start}>Connect<//></div>`,
    connect: () => html`<${Head} t=${`Connecting ${a.name}`} n="This takes a few seconds."/><div style="padding:0 34px">${CHECK.map((_, i) => html`<${Check} i=${i} s=${i < a.at ? "yes" : i === a.at ? "spin" : "wait"}/>`)}</div><div class="foot"><${Btn} k="q m" act=${() => { S.run = {}; go("server"); }}>Cancel<//></div>`,
    done: () => html`<div style="display:grid;place-items:center;margin-bottom:12px"><${Chip} s="connected"/></div><${Head} t=${`${a.name} is ready`} n="Last step: in ChatGPT, add a connector and choose this tunnel."/>
      <div class="row h"><button class="hit" aria-label="Copy tunnel ID" onClick=${() => copyId(a)}/><span class="g">Tunnel ID</span><span class="val cut mono">${a.tid}</span>${I("copy")}</div>
      <div class="foot"><${Btn} k="q m" act=${close}>Done<//><${Btn} k="su m" act=${() => say("Opens ChatGPT, Connectors")}>Open ChatGPT<//></div>`,
  };
  return html`<div id="add" class="win" role="dialog" aria-label="Add a tunnel"><div class="lights"><button aria-label="Close" onClick=${close}/><button tabindex="-1" aria-hidden="true"/><button tabindex="-1" aria-hidden="true"/></div><div key=${a.step}>${body[a.step]()}</div></div>`;
}

// ---- the desktop around it ----
const App = () => html`<div id="review"><span class="t">Tunnelhand</span><span class="n">Design preview, nothing real is touched</span><span class="g"/>
    <${Well} label="Situation" v=${S.scene} of=${Object.entries(SCENES).map(([k, v]) => [k, v[0]])} act=${scene}/>
    <${Well} label="Colour" v=${S.accent} of=${[["sun", "Sun"], ["ink", "Ink"]]} act=${(accent) => set({ accent })}/><button class="ib" aria-label="Light or dark" onClick=${() => set({ theme: S.theme === "dark" ? "light" : "dark" })}>${I(S.theme === "dark" ? "sun" : "moon")}</button></div>
  <div id="stage" onClick=${(e) => { if (S.menu) set({ menu: null }); else if (e.target.id === "stage" && S.panel) set({ panel: false }); }}>
    <div id="bar"><button class="tray" aria-label=${"Tunnelhand, " + overall()[0]} aria-expanded=${S.panel} style="margin-right:206px" onClick=${() => set({ panel: !S.panel, page: null, menu: null })}><${Tray} state=${overall()[0]}/></button><span>Tue 29 Dec  11:54</span></div>
    ${S.win === "settings" && html`<${Settings}/>`}${S.add && html`<${Add}/>`}${S.panel && html`<${Panel}/>`}${S.toast && html`<div id="toast" role="status">${S.toast}</div>`}</div>`;
function paint() { Object.assign(document.documentElement.dataset, { theme: S.theme, accent: S.accent }); render(html`<${App}/>`, document.getElementById("root")); }
addEventListener("keydown", (e) => { if (e.key === "Escape") S.menu ? set({ menu: null }) : S.page ? set({ page: null }) : set({ panel: false }); if (e.key === "," && e.metaKey) { e.preventDefault(); openSettings("general"); } });
// #scene=failed&theme=dark&accent=ink&open=settings:b:health
const h = new URLSearchParams(location.hash.slice(1));
if (h.get("theme")) S.theme = h.get("theme"); if (h.get("accent")) S.accent = h.get("accent");
scene(h.get("scene") in SCENES ? h.get("scene") : "everyday");
const [w, a1, a2] = (h.get("open") || "").split(":");
if (w === "settings") openSettings(a1, a2); if (w === "add") openAdd(a1); if (w === "page") set({ page: a1 }); if (w === "menu") set({ menu: "more" });
