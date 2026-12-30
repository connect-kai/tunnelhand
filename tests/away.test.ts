// Sleep and a lost network, which only NSH's own headless host can play.
import { open, test } from "nsh/test";

const LONG = { timeout: 40000 };

test("after waking and after a network loss it connects again", async () => {
  console.log("do: fresh");
  console.log("do: add-elsewhere");
  await new Promise((done) => setTimeout(done, 4000));
  const app = await open("..");
  await app.waitFor("text:/^Bring in your tunnel/", LONG);
  await app.type("label:New runtime key", "sk-good-key-1234");
  await app.keyboard.press("ctrl+alt+p");
  await app.press("role:button[Bring it in]");
  await app.waitFor("text:1 connected", LONG);
  console.log("do: clients 1");
  await app.wake();
  await app.waitFor("text:Reconnecting", LONG);
  await app.waitFor("text:1 connected", LONG);
  await app.setNetworkState({ kind: "none" });
  await app.waitFor("text:This Mac is offline");
  console.log("do: ctl kill=by-hand");
  await app.waitFor("text:Offline", LONG);
  await app.wait(4000);
  console.log("do: clients 0");
  await app.setNetworkState({ kind: "wifi" });
  await app.waitFor("text:1 connected", LONG);
  console.log("do: clients 1");
}, 120000);
