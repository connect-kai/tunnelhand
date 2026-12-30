// Every journey through the app. `tests/run.py` runs it, and acts on the lines that start with `do: `.
import { expect, open, test } from "nsh/test";

const id = (c: string) => `tunnel_${c.repeat(32)}`;
const SHOTS = "/tmp/tunnelhand-test";
const SERVER = `${SHOTS}/mcp_server.py`;

type App = Awaited<ReturnType<typeof open>>;

/** Changes something outside the app. */
async function world(app: App, what: string, wait = 500) {
  console.log(`do: ${what}`);
  await app.wait(wait);
}

async function shoot(app: App, name: string, window: string) {
  for (const look of ["dark", "light"] as const) {
    await app.setColorScheme(look);
    await app.wait(400);
    await app.window(window).screenshot(`${SHOTS}/${name}-${look}.png`);
  }
}

async function panel(app: App) {
  await app.keyboard.press("ctrl+alt+p");
  await app.waitFor("role:button[More]");
}

const LONG = { timeout: 40000 };

test("someone new adds a tunnel, and it connects", async () => {
  const app = await open("..");
  await app.waitFor("text:Welcome to Tunnelhand", { timeout: 15000 });
  await app.wait(1000);
  await shoot(app, "01-hello", "add");
  await app.press("text:Get started");
  await app.waitFor("text:Add a tunnel");
  await app.type("label:Name", "Project files");
  await app.type("label:Tunnel ID", id("a"));
  await app.type("label:New runtime key", "sk-good-key-1234");
  await shoot(app, "02-tunnel", "add");
  await app.press("role:button[Continue]");
  await app.waitFor("text:Choose the MCP server");
  await app.type("label:Command", "python3");
  await app.type("label:Arguments", SERVER);
  await app.press("text:Add a variable");
  await app.type("label:Variable name", "SERVER_NAME");
  await app.type("label:Variable value", "hidden-value");
  await shoot(app, "03-server", "add");
  await app.press("role:button[Connect]");
  await app.wait(200);
  await app.window("add").screenshot(`${SHOTS}/04-connecting.png`);
  await app.waitFor("text:Project files is ready", LONG);
  await shoot(app, "05-done", "add");
  await world(app, "clients 1");
  await world(app, "secrets");
  await world(app, `ctl ask=${id("a")}`);
  await panel(app);
  await app.waitFor("text:1 connected", LONG);
  await app.wait(6000);
  await shoot(app, "06-panel", "panel");
  // It was asked, so it is known by its name now.
  await app.press("role:button[Project files, details]");
  await app.waitFor("text:hidden-value");
  await shoot(app, "07-page", "panel");
}, 120000);

test("it is still there the next time, with a second tunnel beside it", async () => {
  const app = await open("..");
  await app.waitFor("text:1 connected", LONG);
  await world(app, "clients 1");
  await app.press("text:Add a tunnel");
  await app.waitFor("label:Tunnel ID");
  await app.type("label:Name", "Notes");
  await app.type("label:Tunnel ID", id("a"));
  await app.waitFor("text:Project files already uses this tunnel. Each tunnel serves one MCP server.");
  await shoot(app, "08-twin", "add");
  expect(app.enabled("role:button[Continue]")).toBe(false);
  await app.clear("label:Tunnel ID");
  await app.type("label:Tunnel ID", id("b"));
  // The key of the first one is chosen already.
  await app.press("role:button[Continue]");
  await app.press("text:Web address");
  await app.type("label:Address", "http://127.0.0.1:8792/mcp");
  await shoot(app, "09-address", "add");
  await app.press("role:button[Connect]");
  await app.waitFor("text:Notes is ready", LONG);
  await app.press("role:button[Done]");
  await world(app, "clients 2");
  await world(app, "alone");
}, 120000);

test("what breaks comes back by itself", async () => {
  const app = await open("..");
  await app.waitFor("text:2 connected", LONG);
  await world(app, "ctl kill=notes");
  await world(app, "clients 1");
  await app.wait(8000);
  await app.waitFor("text:2 connected", LONG);
  await world(app, "clients 2");
  await world(app, "server down");
  await world(app, "ctl kill=notes");
  await app.waitFor("text:Notes can’t connect", LONG);
  await shoot(app, "10a-server-down", "panel");
  await world(app, "server up");
  await app.waitFor("text:2 connected", { timeout: 60000 });
  await world(app, "service down");
  await app.waitFor("text:Reconnecting", LONG);
  await shoot(app, "10-reconnecting", "panel");
  await world(app, "service up");
  // The client tries again after up to 10 s, and its first answer may take 30 s more.
  await app.waitFor("text:2 connected", { timeout: 90000 });
  await world(app, "clients 2");
}, 260000);

test("a refused key says so, and trying again helps", async () => {
  const app = await open("..");
  await app.waitFor("text:2 connected", LONG);
  await world(app, "ctl refuse=1");
  await app.waitFor("text:2 failed", LONG);
  await shoot(app, "11-refused", "panel");
  await app.press("role:button[Details]");
  await app.waitFor("text:Refused the key");
  await shoot(app, "12-refused-page", "panel");
  await world(app, "ctl refuse=0");
  await app.press("role:button[Try again]");
  await app.press("role:button[Back]");
  await app.waitFor("text:2 connected", LONG);
  await world(app, "clients 2");
}, 120000);

test("switches, settings and removing", async () => {
  const app = await open("..");
  await app.waitFor("text:2 connected", LONG);
  await app.press("label:Connect Notes");
  await app.waitFor("text:Disconnected", LONG);
  await app.wait(3000);
  await world(app, "clients 1");
  await shoot(app, "13-one-off", "panel");
  await app.press("role:button[More]");
  await app.waitFor("text:Disconnect all");
  await app.wait(300);
  await shoot(app, "14-menu", "panel");
  await app.keyboard.press("Escape");
  await app.wait(300);
  if (!app.count("role:button[Settings]")) await panel(app);
  await app.press("role:button[Settings]");
  await app.waitFor("text:Tell me when a tunnel fails");
  await app.wait(600);
  await shoot(app, "15-general", "settings");
  await app.press("text:Runtime keys");
  await app.wait(300);
  await shoot(app, "16-keys", "settings");
  await app.press("text:Project files >> nth=0");
  await app.wait(300);
  await shoot(app, "17-setup", "settings");
  await app.press("text:Advanced settings");
  await app.wait(400);
  await shoot(app, "18-advanced", "settings");
  await app.press("text:Health");
  await app.wait(300);
  await shoot(app, "19-health", "settings");
  await app.press("text:Log");
  await app.wait(1500);
  await shoot(app, "20-log", "settings");
  await app.press("text:Notes >> nth=0");
  await app.press("text:Setup");
  await app.press("text:Remove tunnel…");
  await app.wait(400);
  await shoot(app, "21-remove", "settings");
  await app.press("role:button[Remove]");
  await app.waitFor("text:Notes", { state: "gone" });
  await world(app, "clients 1");
}, 120000);

test("quitting disconnects", async () => {
  const app = await open("..");
  await app.waitFor("text:1 connected", LONG);
  await app.press("role:button[More]");
  await app.press("text:Quit Tunnelhand").catch(() => {});
  await app.wait(4000).catch(() => {});
  console.log("do: clients 0");
}, 60000);

test("a tunnel set up by hand is found and taken as it runs", async () => {
  console.log("do: fresh");
  console.log("do: add-elsewhere");
  await new Promise((done) => setTimeout(done, 4000));
  const app = await open("..");
  await app.waitFor("text:Bring in your tunnel", LONG);
  await app.type("label:New runtime key", "sk-good-key-1234");
  await shoot(app, "22-import", "add");
  await app.press("role:button[Bring it in]");
  await app.wait(3000);
  await world(app, "clients 1");
  // OpenAI says both an organisation and a workspace own it; it has to start with that too. No
  // window is open now, so what runs is looked at; away.test.ts reads what the panel says.
  await world(app, "ctl kill=by-hand");
  await world(app, "clients 0");
  await app.wait(12000);
  await world(app, "clients 1");
}, 120000);
