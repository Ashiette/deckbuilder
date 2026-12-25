// Installs the Windows app as a person would, starts it, asks it a few things, and removes it. Run on Windows by
// .github/workflows/build.yml:  node scripts/windows-check.mjs <installer.exe> <folder for the pictures>
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const [installer, pictures = "windows-check"] = process.argv.slice(2);
const dir = join(process.env.LOCALAPPDATA, "Khonsu");
const data = join(process.env.APPDATA, "fr.madwar.deckbuilder", "deckbuilder.sqlite");
const PORT = 9333;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(what, f, seconds = 60) {
  let last;
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await wait(500)) {
    try {
      const got = await f();
      if (got) return console.log(`ok  ${what}`), got;
    } catch (e) {
      last = e;
    }
  }
  throw new Error(`${what}: not after ${seconds} s${last ? ` (${last.message ?? last})` : ""}`);
}

/** Talks to the app's page (WebView2 is Chromium: its debugging port, opened for this check only). */
async function page() {
  const list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
  const p = list.find((x) => x.type === "page" && x.title.startsWith("Khonsu"));
  if (!p) return null;
  const ws = new WebSocket(p.webSocketDebuggerUrl);
  await new Promise((ok, no) => ((ws.onopen = ok), (ws.onerror = () => no(new Error("no connection to the page")))));
  let n = 0;
  const waiting = new Map();
  ws.onmessage = (m) => {
    const a = JSON.parse(m.data);
    waiting.get(a.id)?.(a);
    waiting.delete(a.id);
  };
  const send = (method, params = {}) => new Promise((r) => (waiting.set(++n, r), ws.send(JSON.stringify({ id: n, method, params }))));
  return {
    async run(expression) {
      const { result, error } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (error || result.exceptionDetails) throw new Error(error?.message ?? result.exceptionDetails.exception?.description ?? JSON.stringify(result.exceptionDetails.exception?.value ?? result.exceptionDetails.text));
      return result.result.value;
    },
    async picture(name) {
      const { result } = await send("Page.captureScreenshot", { format: "png" });
      writeFileSync(join(pictures, name), Buffer.from(result.data, "base64"));
    },
    close: () => ws.close(),
  };
}

let app;
async function check() {
  mkdirSync(pictures, { recursive: true });
  execFileSync(resolve(installer), ["/S"], { timeout: 180_000 });
  const exe = await until("installed for this account", () => {
    const f = existsSync(dir) && readdirSync(dir).find((n) => n.endsWith(".exe") && !/uninst/i.test(n));
    return f && join(dir, f);
  });
  const env = { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` };
  app = spawn(exe, { env, stdio: "ignore" });
  const p = await until("the window shows the app", page);
  await until("the interface has started", () => p.run("window.__appStarted === true"));
  await until("the database is there", () => existsSync(data));
  const ask = (cmd, args = {}) => p.run(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
  const info = await ask("app_info");
  if (info.platform !== "windows") throw new Error(`platform: ${info.platform}`);
  console.log(`ok  answers: version ${info.version}`);
  const scan = await ask("scan_ready");
  if (!(scan.printings > 50_000)) throw new Error(`the scanner knows ${scan.printings} printings`);
  console.log(`ok  the card scanner loads: ${scan.printings} printings`);
  if (!(await p.run("isSecureContext && !!navigator.mediaDevices?.getUserMedia"))) throw new Error("no access to a camera from the page");
  console.log("ok  the page may ask for a camera");
  await wait(1500);
  await p.picture("home.png");
  p.close();
  // The whole screen, with the window's frame.
  const shot = resolve(pictures, "screen.png").replaceAll("'", "''");
  try {
    execFileSync("powershell", ["-NoProfile", "-Command", `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $i.Save('${shot}')`]);
  } catch {
    console.log("    (no picture of the whole screen)");
  }
  const second = spawn(exe, { env, stdio: "ignore" });
  await until("a second start hands over to the open window", () => second.exitCode !== null, 20);
  if (app.exitCode !== null) throw new Error(`the app stopped by itself (${app.exitCode})`);
  app.kill();
  await until("closed", () => app.exitCode !== null || app.signalCode !== null, 20);
  await wait(2000);
  execFileSync(join(dir, readdirSync(dir).find((n) => /uninst.*\.exe$/i.test(n))), ["/S"], { timeout: 60_000 });
  await until("removed", () => !existsSync(exe));
  if (!existsSync(data)) throw new Error("removing the app also removed the collection");
  console.log("ok  the collection is kept after removing the app");
}
check().then(
  () => process.exit(0),
  (e) => {
    console.error(`FAILED  ${e.message}`);
    app?.kill();
    process.exit(1);
  },
);
