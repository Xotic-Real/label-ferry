// Uses the built page as a person would, in a real browser, and compares what it saves with what the
// command-line program writes.
//
// Usage: node tools/browser_check.js BUILT_SITE PROGRAM [SCREENSHOT_FOLDER]
//
// It needs Playwright with Chromium. BUILT_SITE is the folder that `ssg build` wrote, and PROGRAM is label-ferry.
const { chromium } = require("playwright");
const { execFileSync } = require("child_process");
const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");
const assert = require("assert/strict");

const [site, program, pictures] = [path.resolve(process.argv[2]), path.resolve(process.argv[3]), process.argv[4]];
const kinds = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml" };
const work = fs.mkdtempSync(path.join(os.tmpdir(), "ferry-check-"));

// Every request that reaches either of the two servers. The second one stands for the rest of the internet.
const reached = [];
const outside = http.createServer((request, answer) => {
  reached.push(`outside: ${request.method} ${request.url}`);
  answer.writeHead(200, { "access-control-allow-origin": "*" });
  answer.end();
});
outside.on("upgrade", (request, socket) => {
  reached.push(`outside: upgrade ${request.url}`);
  socket.destroy();
});
const server = http.createServer((request, answer) => {
  reached.push(`own: ${request.method} ${request.url}`);
  let place = path.join(site, decodeURIComponent(new URL(request.url, "http://x").pathname).replace(/^\/label-ferry/, ""));
  if (fs.existsSync(place) && fs.statSync(place).isDirectory()) place = path.join(place, "index.html");
  if (!fs.existsSync(place)) {
    answer.writeHead(404);
    return answer.end();
  }
  answer.writeHead(200, { "content-type": kinds[path.extname(place)] || "application/octet-stream" });
  answer.end(fs.readFileSync(place));
});

const TXID = "f91d0a8a78462bc59398f2c5d7a84fcff491c26ba54c4833478b202796c8aafd";
const ADDRESS = "bc1q34aq5drpuwy3wgl9lhup9892qp6svr8ldzyy7c";
const PHRASE = "legal winner thank year wave sausage worth useful legal winner thank yellow";

(async () => {
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  await new Promise((done) => outside.listen(0, "127.0.0.1", done));
  const address = `http://127.0.0.1:${server.address().port}/label-ferry/`;
  const browser = await chromium.launch();
  let count = 0;

  // A new page, whose every request and complaint is kept.
  const open = async (options = {}, where = address, before = null) => {
    const context = await browser.newContext({ viewport: { width: 1200, height: 900 }, acceptDownloads: true, ...options });
    const page = await context.newPage();
    if (before) await page.addInitScript(before);
    page.said = [];
    page.asked = [];
    // Questions that the page asks, and what is answered.
    page.questions = [];
    page.answer = true;
    page.on("dialog", (dialog) => {
      if (dialog.type() === "beforeunload") return null;
      page.questions.push(dialog.message());
      return page.answer ? dialog.accept() : dialog.dismiss();
    });
    page.on("console", (message) => page.said.push(message.text()));
    page.on("pageerror", (error) => page.said.push(String(error)));
    page.on("request", (request) => {
      if (!request.url().startsWith("blob:") && !request.url().startsWith("data:")) page.asked.push(request.url());
    });
    await page.goto(where);
    await page.waitForSelector("#ferry.ready");
    return page;
  };
  const test = async (name, run) => {
    try {
      await run();
      count += 1;
      console.log(`ok   ${name}`);
    } catch (error) {
      console.log(`FAIL ${name}\n${error.stack}`);
      process.exitCode = 1;
    }
  };
  const give = async (page, files) => {
    const list = Object.entries(files).map(([name, text]) => ({ name, mimeType: "text/plain", buffer: Buffer.from(text) }));
    const before = await page.locator("#files > li").count();
    await page.setInputFiles("#pick", list);
    await page.waitForFunction((wanted) => document.querySelectorAll("#files > li").length === wanted, before + list.length);
  };
  const labels = (page) => page.$$eval("#rows .tag input", (inputs) => inputs.map((input) => input.value));
  const filters = (page) => page.$$eval("#filters button", (buttons) => buttons.map((button) => button.textContent.replace(/\s+/g, " ")));
  const saved = async (page, button = "#save") => {
    // The browser holds back a page that saves more than ten files at once.
    await page.waitForTimeout(250);
    const [download] = await Promise.all([page.waitForEvent("download"), page.click(button)]);
    return { name: download.suggestedFilename(), text: fs.readFileSync(await download.path(), "utf8") };
  };
  const picture = async (page, name) => {
    if (pictures) await page.screenshot({ path: path.join(pictures, `${name}.png`), fullPage: true });
  };
  const byProgram = (files, target, ...more) => {
    const folder = fs.mkdtempSync(path.join(work, "case-"));
    const names = Object.entries(files).map(([name, text]) => {
      fs.writeFileSync(path.join(folder, name), text);
      return name;
    });
    execFileSync(program, [...names, "--to", target, "--out", "out", ...more], { cwd: folder, stdio: ["ignore", "ignore", "inherit"] });
    return fs.readFileSync(path.join(folder, "out"), "utf8");
  };
  const sum = (page) => page.$$eval("#manifest tr", (rows) => rows.map((row) => row.innerText.replace(/\s+/g, " ").trim()));

  const example = {};
  for (const name of ["laptop-sparrow.jsonl", "old-wallet-electrum.json"]) example[name] = fs.readFileSync(path.join(__dirname, "../site/tool/examples", name), "utf8");

  await test("loads nothing but itself, and says nothing", async () => {
    const page = await open();
    assert.deepEqual(page.asked, [address]);
    assert.deepEqual(page.said, []);
    assert.equal(await page.isVisible("#step-check"), false);
    await picture(page, "start");
  });

  await test("the page can't connect to anything, not even to its own site", async () => {
    const page = await open();
    const before = reached.length;
    const tried = await page.evaluate(async ([own, other]) => {
      const refused = [];
      document.addEventListener("securitypolicyviolation", (event) => refused.push(event.effectiveDirective));
      const results = [];
      for (const url of [own, other]) {
        results.push(await fetch(`${url}fetch?secret`).then(() => "went", () => "refused"));
        results.push(await fetch(`${url}post`, { method: "POST", mode: "no-cors", body: "secret" }).then(() => "went", () => "refused"));
        navigator.sendBeacon(`${url}beacon`, "secret");
        for (const make of [() => new WebSocket(`${url.replace(/^http/, "ws")}socket`), () => new EventSource(`${url}events`), () => new Worker(`${url}worker.js`)]) {
          try {
            make().onopen = () => results.push("went");
          } catch {
            results.push("refused");
          }
        }
        for (const [tag, name] of [["script", "src"], ["iframe", "src"], ["video", "src"], ["object", "data"], ["link", "href"]]) {
          const element = document.createElement(tag);
          if (tag === "link") element.rel = "stylesheet";
          element[name] = `${url}${tag}?secret`;
          document.body.append(element);
        }
      }
      const image = new Image();
      image.src = `${other}image?secret`;
      const form = document.createElement("form");
      form.action = `${other}form`;
      document.body.append(form);
      form.submit();
      const script = document.createElement("script");
      script.textContent = "window.ran = true";
      document.body.append(script);
      const run = document.createElement("div");
      run.setAttribute("onclick", "window.ran = true");
      document.body.append(run);
      run.click();
      await new Promise((done) => setTimeout(done, 700));
      return { results, refused: [...new Set(refused)].sort(), ran: Boolean(window.ran), here: location.href };
    }, [address, `http://127.0.0.1:${outside.address().port}/`]);
    assert.ok(!tried.results.includes("went"), JSON.stringify(tried));
    assert.equal(tried.ran, false);
    assert.equal(tried.here, address);
    for (const directive of ["connect-src", "form-action", "img-src", "script-src-elem", "script-src-attr", "frame-src", "worker-src", "style-src-elem"]) assert.ok(tried.refused.includes(directive), `${directive} in ${tried.refused}`);
    assert.deepEqual(reached.slice(before), []);
  });

  await test("the made-up labels show every part of the tool, and the sum adds up", async () => {
    const page = await open();
    await page.click("#example");
    await page.waitForSelector("#rows .row");
    assert.equal((await labels(page)).length, 11);
    assert.deepEqual(await filters(page), ["All 11", "Worth a look 1", "Put right 2", "Frozen 1"]);
    assert.deepEqual(await sum(page), ["15 entries read", "− 1 couldn’t be read", "− 1 had no label", "− 2 about the same thing as another entry, and one with it now", "= 11 in labels.jsonl, for Sparrow 6: The note of which wallet it came from is left out, so that Sparrow can’t skip the label because of it. Show 1: Sparrow will freeze this coin, since your file says that it is frozen. Show"]);
    assert.equal(await page.isChecked("#origin"), false);
    await picture(page, "example");
    const file = await saved(page);
    assert.equal(file.name, "labels.jsonl");
    assert.equal(file.text, byProgram(example, "sparrow"));
    assert.ok(await page.isVisible("#next") && await page.isVisible('[data-to="sparrow"]') && !(await page.isVisible('[data-to="electrum"]')));
    await page.check("#origin");
    assert.equal((await saved(page)).text, byProgram(example, "sparrow", "--origin", "keep"));
    // Sparrow is chosen already, so it comes last.
    const targets = await page.$$eval("#targets input", (inputs) => inputs.map((input) => input.value));
    assert.equal(targets.length, 12);
    for (const target of [...targets.slice(1), targets[0]]) {
      await page.check(`input[value=${target}]`);
      assert.equal(await page.isVisible("#next"), false);
      const file = await saved(page);
      assert.equal(file.text, byProgram(example, target, "--origin", "keep"), target);
      assert.deepEqual(await page.$$eval("#next .to:not([hidden])", (steps) => steps.map((step) => step.dataset.to)), [target]);
      assert.ok((await page.innerText(`#next [data-to=${target}]`)).includes(file.name), `the steps for ${target} name ${file.name}`);
      // Every count adds up, whichever wallet it is for.
      const numbers = await page.$$eval("#manifest td.number", (cells) => cells.map((cell) => Number(cell.textContent)));
      assert.equal(numbers[0], numbers.slice(1).reduce((sum, number) => sum + number), target);
    }
    await page.check("input[value=table]");
    assert.equal(await page.isVisible("#origin-line"), false);
    await page.check("input[value=electrum]");
    assert.ok((await sum(page)).some((line) => line.startsWith("− 1 that can’t come along. Show them 1: Electrum doesn’t take in labels on inputs of transactions.")), (await sum(page)).join("\n"));
    await page.click("#manifest .link");
    assert.deepEqual(await labels(page), ["Paid with the May coins"]);
    const report = await saved(page, "#report");
    assert.equal(report.name, "label-report.txt");
    assert.ok(report.text.includes("NOT IN THE NEW FILE\n  input ") && report.text.includes("laptop-sparrow.jsonl, line 8: a text has no closing quotation mark."), report.text);
    assert.deepEqual(page.said, []);
  });

  await test("choosing, editing and leaving out", async () => {
    const page = await open();
    await page.click("#example");
    await page.click("#filters [data-filter=look]");
    assert.deepEqual(await labels(page), ["Savings: don't touch / Savings"]);
    await page.click('#rows .choice:has-text("in old-wallet-electrum.json")');
    await page.waitForFunction(() => document.querySelector("#rows .tag input").value === "Savings");
    assert.deepEqual(await filters(page), ["All 11", "Worth a look 0", "Put right 2", "Frozen 1"]);
    assert.equal(await page.evaluate(() => document.activeElement.className), "choice");
    await page.click("#filters [data-filter=all]");
    // Typing and going on with the Tab key leaves the focus on what comes next in the same row.
    const first = page.locator("#rows .tag input").first();
    await first.fill("Rent, June =1+1");
    await first.press("Tab");
    await page.waitForSelector("#rows .row [data-part=undo]");
    assert.equal(await page.evaluate(() => document.activeElement.dataset.part), "leave");
    // The Enter key goes to the next label.
    await first.focus();
    await first.press("Enter");
    assert.equal(await page.evaluate(() => [...document.querySelectorAll("#rows .tag input")].indexOf(document.activeElement)), 1);
    await page.click("#rows .row:nth-child(2) [data-part=leave]");
    await page.waitForSelector("#rows .row:nth-child(2).out");
    assert.deepEqual(await filters(page), ["All 11", "Put right 1", "Frozen 1", "Left out 1"]);
    let file = await saved(page);
    assert.equal(file.text.split("\n").length - 1, 10);
    assert.ok(file.text.includes('"label":"Rent, June =1+1"') && file.text.includes('"label":"Savings"') && !file.text.includes("Birthday"));
    await page.click("#rows .row:nth-child(2) [data-part=leave]");
    await page.click("#rows .row:nth-child(1) [data-part=undo]");
    await page.waitForFunction(() => document.querySelector("#rows .tag input").value === "Rent, May");
    file = await saved(page);
    assert.ok(file.text.includes("Birthday") && file.text.includes('"label":"Rent, May"'));
    // An empty label is left out, and comes back.
    await first.fill("");
    await first.press("Enter");
    await page.waitForSelector("#rows .row:nth-child(1).out");
    await page.click("#rows .row:nth-child(1) [data-part=leave]");
    await page.waitForFunction(() => document.querySelector("#rows .tag input").value === "Rent, May");
    assert.deepEqual(page.said, []);
  });

  await test("a spreadsheet goes out and comes back the same", async () => {
    const page = await open();
    const odd = { "a.jsonl": ["=HYPERLINK(1)", "+61", "two, \"three\"", "é 😀", "'quoted'"].map((label, n) => JSON.stringify({ type: "output", ref: `${TXID}:${n}`, label, ...(n % 2 ? { spendable: false } : {}), height: 5 })).join("\n") };
    await give(page, odd);
    await page.check("input[value=standard]");
    const before = (await saved(page)).text;
    await page.check("input[value=table]");
    const sheet = await saved(page);
    assert.ok(sheet.text.startsWith("\ufefftype,ref,label,origin,spendable,other\r\n") && sheet.text.includes("'=HYPERLINK(1)"));
    const again = await open();
    await give(again, { "labels.csv": sheet.text });
    await again.check("input[value=standard]");
    assert.equal((await saved(again)).text, before);
  });

  await test("an odd spreadsheet asks which column has the labels", async () => {
    const page = await open();
    await give(page, { "mine.csv": `When,Reference,Who\n2026,${TXID},Dave\n2027,${ADDRESS},Sam\n` });
    assert.ok((await page.innerText("#files")).includes("Choose the column"));
    assert.equal(await page.isVisible("#step-check"), false);
    await picture(page, "columns");
    await page.selectOption('[data-part="label"]', "2");
    assert.deepEqual(await labels(page), ["Dave", "Sam"]);
    await page.selectOption('[data-part="reference"]', { label: "When" });
    assert.ok((await filters(page)).includes("Worth a look 2"));
    await page.selectOption('[data-part="reference"]', { label: "whatever the tool finds" });
    assert.deepEqual(await filters(page), ["All 2"]);
  });

  await test("a list that only looks like recovery words is refused in other words", async () => {
    const page = await open();
    await give(page, { "week.csv": `Txid,Label\n${TXID},"rice, bread, milk, cheese, butter, egg, sugar, salt, onion, garlic, tomato, potato"\n` });
    const words = await page.innerText("#files .bad");
    assert.ok(words.includes("week.csv has 12 words in a row that are all on the list that recovery words come from, on line 2") && words.includes("If they are ordinary words, put one between them"), words);
    assert.ok(!words.includes("garlic"));
  });

  await test("recovery words are refused and leave no trace", async () => {
    const page = await open();
    await page.click("#paste");
    await page.fill("#paste-text", `{"type":"addr","ref":"${ADDRESS}","label":"${PHRASE}"}`);
    await page.click("#paste-open");
    await page.waitForSelector("#files .bad[role=alert]");
    assert.ok((await page.innerText("#files")).includes("what looks like recovery words"));
    assert.ok(!(await page.evaluate(() => document.documentElement.outerHTML + [...document.querySelectorAll("input, textarea")].map((field) => field.value).join())).includes("sausage"));
    assert.equal(await page.isVisible("#step-check"), false);
    await picture(page, "secret");
  });

  await test("what a file says is shown as text and never run", async () => {
    const page = await open();
    const nasty = '<img src=x onerror="window.ran=1"><script>window.ran=1</script>';
    await give(page, { [`${nasty}.jsonl`.replaceAll("/", "")]: `${JSON.stringify({ type: nasty, ref: nasty, label: nasty, origin: nasty })}\n${nasty}\n`, "x.csv": `${nasty.replaceAll(",", "")},Txid,Label\n1,${TXID},"${nasty.replaceAll('"', '""')}"\n` });
    await page.click("#files summary");
    await page.waitForTimeout(200);
    assert.equal(await page.evaluate(() => window.ran), undefined);
    assert.equal((await labels(page)).filter((label) => label === nasty).length, 2);
    assert.equal(await page.$$eval("#ferry img, #ferry script", (found) => found.length), 0);
  });

  // Drops files as a person would, in which a name without a dot stands for a folder.
  const drop = (page, files) =>
    page.evaluate((files) => {
      const real = File.prototype.arrayBuffer;
      File.prototype.arrayBuffer = function () {
        return this.name.includes(".") ? real.call(this) : Promise.reject(new DOMException("a folder", "NotFoundError"));
      };
      const data = new DataTransfer();
      for (const [name, text] of Object.entries(files)) data.items.add(new File([text], name));
      document.body.dispatchEvent(new DragEvent("drop", { dataTransfer: data, bubbles: true, cancelable: true }));
    }, files);
  const onScreen = (page, what) =>
    page.waitForFunction((what) => {
      const box = document.querySelector(what)?.getBoundingClientRect();
      return box && box.top >= 0 && box.bottom <= innerHeight;
    }, what);
  const many = Array.from({ length: 40 }, (_, n) => JSON.stringify({ type: "output", ref: `${TXID}:${n}`, label: `Label ${n}` })).join("\n");

  await test("a warning is on the screen, though other files are fine", async () => {
    const page = await open();
    await give(page, { "good.jsonl": many, "recovery.txt": PHRASE, "more.json": JSON.stringify({ [ADDRESS]: "Dave" }) });
    await onScreen(page, "#files .bad");
    assert.equal(await page.getAttribute("#files .bad", "role"), "alert");
    assert.equal((await filters(page))[0], "All 41");
    // It is read out once, and not each time that the list is drawn again.
    await page.click('#files [aria-label="Close more.json"]');
    assert.equal(await page.getAttribute("#files .bad", "role"), null);
    // The same for a file that asks for something.
    await give(page, { "mine.csv": `When,Reference,Who\n2026,${TXID},Dave\n` });
    await onScreen(page, "#files .file:nth-child(3).stop");
  });

  await test("a folder or a huge file doesn't stop the others", async () => {
    const page = await open();
    await drop(page, { "a.json": JSON.stringify({ [ADDRESS]: "Dave" }), "My labels": "", "b.json": JSON.stringify({ [TXID]: "Rent" }) });
    await page.waitForSelector("#rows .row");
    assert.deepEqual((await labels(page)).sort(), ["Dave", "Rent"]);
    await onScreen(page, "#broken");
    assert.equal(await page.innerText("#broken"), "My labels couldn’t be read. If it is a folder, open the files in it instead.");
    await drop(page, { "big.json": "0".repeat(20e6 + 1), "c.json": JSON.stringify({ [`${TXID}:1`]: "Food" }) });
    await page.waitForFunction(() => document.querySelectorAll("#files > li").length === 3);
    assert.equal(await page.innerText("#broken"), "big.json is over 20 MB, far more than any file of labels, so it wasn’t opened.");
    await give(page, { "d.json": "{}" });
    assert.equal(await page.isVisible("#broken"), false);
  });

  await test("says so if the tool itself breaks down", async () => {
    const page = await open({}, address, () => {
      const real = WebAssembly.instantiate;
      WebAssembly.instantiate = async (bytes) => {
        const { exports } = (await real(bytes)).instance;
        return { instance: { exports: { ...exports, open: (size) => { if (size === 8) throw new WebAssembly.RuntimeError("unreachable"); return exports.open(size); } } } };
      };
    });
    await give(page, { "a.json": JSON.stringify({ [ADDRESS]: "Dave" }) });
    await page.setInputFiles("#pick", [{ name: "bad.json", mimeType: "text/plain", buffer: Buffer.from("{}") }]);
    await onScreen(page, "#broken");
    assert.ok((await page.innerText("#broken")).includes("Reload this page"));
  });

  await test("a click right after typing counts, however slow it is", async () => {
    const page = await open();
    await give(page, { "a.json": JSON.stringify({ [ADDRESS]: "Dave", [TXID]: "Rent", [`${TXID}:1`]: "Food" }) });
    const row = (n) => `#rows .row:nth-child(${n})`;
    const slowly = async (what) => {
      await page.hover(what);
      await page.mouse.down();
      await page.waitForTimeout(150);
      await page.mouse.up();
    };
    await page.fill(`${row(1)} input`, "typed");
    await slowly(`${row(1)} [data-part=leave]`);
    await page.waitForSelector(`${row(1)}.out`);
    await slowly(`${row(1)} [data-part=leave]`);
    await page.waitForSelector(`${row(1)}:not(.out)`);
    assert.equal((await labels(page))[0], "typed");
    await page.fill(`${row(1)} input`, "typed more");
    await slowly(`${row(1)} [data-part=undo]`);
    await page.waitForFunction(() => document.querySelector("#rows .tag input").value !== "typed more");
    // The buttons outside the row are drawn again too.
    await page.fill(`${row(2)} input`, "other");
    await page.check("input[value=trezor]");
    await page.fill(`${row(2)} input`, "another");
    await slowly("#manifest .link");
    await page.waitForSelector("#filters [data-filter=behind][aria-pressed=true]");
  });

  await test("the list of what can't come along says why, and follows the wallet", async () => {
    const page = await open();
    await give(page, { "a.jsonl": [{ type: "tx", ref: TXID, label: "Rent" }, { type: "addr", ref: ADDRESS, label: "Dave" }, { type: "output", ref: `${TXID}:0`, spendable: false }].map((line) => JSON.stringify(line)).join("\n") });
    assert.ok((await page.innerText("#files")).includes("2 entries with labels, 1 frozen coin without one."));
    await page.check("input[value=trezor]");
    await page.click("#manifest .link");
    assert.deepEqual(await filters(page), ["All 3", "Frozen 1", "Can’t come along 2"]);
    assert.equal(await page.evaluate(() => document.activeElement.dataset.filter), "behind");
    assert.deepEqual(await page.$$eval("#rows .row .note", (notes) => notes.map((note) => note.textContent)), ["Trezor Suite doesn’t take in labels on transactions.", "This coin is frozen, and Trezor Suite has no way to freeze one. So nothing stops it from being spent there."]);
    // A change to one of them leaves the reason there.
    await page.fill("#rows .tag input", "Rent, May");
    await page.press("#rows .tag input", "Tab");
    await page.waitForSelector("#rows [data-part=undo]");
    assert.equal(await page.innerText("#rows .row .note"), "Trezor Suite doesn’t take in labels on transactions.");
    await page.check("input[value=electrum]");
    assert.deepEqual(await page.$$eval("#rows .row .note", (notes) => notes.map((note) => note.textContent)), ["This coin is frozen, and Electrum can’t learn that from this file. Freeze it again there."]);
    await page.check("input[value=sparrow]");
    assert.deepEqual(await filters(page), ["All 3", "Frozen 1"]);
    assert.equal((await labels(page)).length, 3);
  });

  await test("each remark in the count shows the entries that it is about", async () => {
    const page = await open();
    const lines = Array.from({ length: 200 }, (_, n) => JSON.stringify({ type: "output", ref: `${TXID}:${n}`, label: `Coin ${n}`, ...(n === 150 || n === 160 ? { spendable: false } : {}) }));
    await give(page, { "coins.jsonl": lines.join("\n") });
    await page.check("input[value=electrum]");
    await page.click('#manifest li:has-text("This coin is frozen") .link');
    assert.deepEqual(await labels(page), ["Coin 150", "Coin 160"]);
    assert.deepEqual(await filters(page), ["All 200", "Frozen 2", "This remark 2"]);
    assert.equal(await page.innerText("#found"), "2 entries. This coin is frozen, and Electrum can’t learn that from this file. Freeze it again there.");
    // Another wallet doesn't get that remark.
    await page.check("input[value=sparrow]");
    assert.deepEqual(await filters(page), ["All 200", "Frozen 2"]);
    await page.click("#filters [data-filter=frozen]");
    assert.deepEqual(await labels(page), ["Coin 150", "Coin 160"]);
    await page.click("#filters [data-filter=all]");
    await page.fill("#query", "frozen");
    await page.waitForFunction(() => document.querySelector("#found").textContent === "2 entries found.");
  });

  await test("closing a file right after typing changes nothing else", async () => {
    for (const touch of [false, true]) {
      const page = await open(touch ? { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } : {});
      const id = (n) => String(n).repeat(64);
      await give(page, { "a.json": JSON.stringify({ [ADDRESS]: "Alice", [`${TXID}:1`]: "Bob" }) });
      await give(page, { "b.json": JSON.stringify({ [id(1)]: "Rent", [id(2)]: "Food", [id(3)]: "Car" }) });
      await page.fill("#rows .row:nth-child(1) input", "Alice typed");
      const close = '#files [aria-label="Close a.json"]';
      if (touch) await page.tap(close);
      else {
        await page.hover(close);
        await page.mouse.down();
        await page.waitForTimeout(120);
        await page.mouse.up();
      }
      await page.waitForFunction(() => document.querySelectorAll("#files > li").length === 1);
      await page.waitForTimeout(100);
      assert.deepEqual(await labels(page), ["Rent", "Food", "Car"]);
      await page.fill("#rows .row:nth-child(1) input", "Rent for May");
      await page.press("#rows .row:nth-child(1) input", "Enter");
      await page.check("input[value=electrum]");
      assert.deepEqual(JSON.parse((await saved(page)).text), { [id(1)]: "Rent for May", [id(2)]: "Food", [id(3)]: "Car" });
    }
  });

  await test("a remark for one wallet doesn't stay when another is chosen right after typing", async () => {
    const page = await open();
    await give(page, { "a.json": JSON.stringify({ [TXID]: "Rent", [ADDRESS]: "Dave" }) });
    await page.check("input[value=trezor]");
    await page.click("#manifest .link");
    await page.fill("#rows .tag input", "Rent for May");
    await page.check("input[value=electrum]");
    await page.waitForTimeout(100);
    assert.ok(!(await page.innerText("#rows")).includes("Trezor"));
    assert.deepEqual(await labels(page), ["Rent for May", "Dave"]);
  });

  await test("settling some and going on loses none", async () => {
    const page = await open();
    const file = (word) => Array.from({ length: 100 }, (_, n) => JSON.stringify({ type: "output", ref: `${TXID}:${n}`, label: `${word} ${n}` })).join("\n");
    await give(page, { "a.jsonl": file("a"), "b.jsonl": file("b") });
    await page.click("#filters [data-filter=look]");
    for (let n = 1; n <= 10; n += 1) {
      await page.click(`#rows .row:nth-child(${n}) .choice >> nth=0`);
      await page.waitForSelector(`#rows .row:nth-child(${n}) [data-part=undo]`);
    }
    assert.equal(await page.innerText("#more"), "Show 40 more");
    await page.click("#more");
    const all = await labels(page);
    assert.equal(all.length, 100);
    assert.deepEqual(all.slice(8, 12), ["a 8", "a 9", "a 10 / b 10", "a 11 / b 11"]);
    assert.deepEqual([all[59], all[60], all[99]], ["a 59 / b 59", "a 60 / b 60", "a 99 / b 99"]);
    assert.equal(await page.isVisible("#more"), false);
  });

  await test("what was left out asks again when a file has something new for it", async () => {
    const page = await open();
    await give(page, { "old.json": JSON.stringify({ [TXID]: "test" }) });
    await page.click("#rows [data-part=leave]");
    await page.waitForSelector("#rows .out");
    await give(page, { "laptop.json": JSON.stringify({ [TXID]: "House deposit" }) });
    assert.deepEqual(await filters(page), ["All 1", "Worth a look 1", "Left out 1"]);
    assert.deepEqual(await page.$$eval("#rows .choice b", (names) => names.map((name) => name.textContent)), ["test", "House deposit", "Leave it out"]);
    await page.click("#rows .choice:has-text('Leave it out')");
    await page.waitForFunction(() => !document.querySelector("#rows .choice"));
    assert.deepEqual(await filters(page), ["All 1", "Left out 1"]);
    // Choosing one of them brings it back.
    await give(page, { "phone.json": JSON.stringify({ [TXID]: "Deposit" }) });
    await page.click("#rows .choice:has-text('House deposit')");
    await page.waitForFunction(() => document.querySelector("#rows .tag input").value === "House deposit");
    assert.ok((await saved(page)).text.includes("House deposit"));
  });

  await test("a list is chosen with the arrow keys", async () => {
    const page = await open();
    await give(page, { "mine.csv": `Txid,One,Two,Three\n${TXID},a,b,c\n` });
    const list = '#files [data-part="label"]';
    await page.selectOption(list, "1");
    await page.focus(list);
    await page.press(list, "ArrowDown");
    await page.waitForFunction(() => document.querySelector("#rows .tag input").value === "b");
    assert.equal(await page.evaluate(() => document.activeElement.dataset.part), "label");
    await page.press(list, "ArrowDown");
    await page.waitForFunction(() => document.querySelector("#rows .tag input").value === "c");
  });

  await test("a pasted text that isn't a label file is read out, and the focus stays near", async () => {
    const page = await open();
    await page.click("#paste");
    await page.fill("#paste-text", "Dear Sam, here are my labels");
    await page.focus("#paste-open");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#files .bad[role=alert]");
    // The next press of the Tab key goes on from the message.
    assert.equal(await page.evaluate(() => document.activeElement.className), "file bad stop");
  });

  await test("saves the labels of one account, with its name on the file", async () => {
    const page = await open();
    const line = (account, n, label) => JSON.stringify({ type: "output", ref: `${TXID}:${n}`, label, origin: `wpkh([d34db33f/84'/0'/${account}'])` });
    const files = { "a.jsonl": [line(0, 0, "a"), line(1, 1, "b"), line(1, 2, "c")].join("\n"), "b.json": JSON.stringify({ [ADDRESS]: "Dave" }) };
    await give(page, { "a.jsonl": files["a.jsonl"] });
    await page.check("input[value=trezor]");
    assert.ok((await page.innerText("#only-line")).includes("choose one account here"));
    assert.deepEqual(await page.$$eval("#only option", (options) => options.map((option) => option.textContent)), ["all 2 wallets or accounts", "wpkh([d34db33f/84'/0'/0']), 1 entry", "wpkh([d34db33f/84'/0'/1']), 2 entries"]);
    await page.selectOption("#only", { index: 2 });
    assert.ok((await sum(page)).some((line) => line.startsWith("− 1 that can’t come along. Show them 1: It belongs to another wallet or account")));
    assert.ok((await page.innerText("#only-line")).includes("In Trezor Suite this is the account Bitcoin #2, unless you gave it another name."));
    let file = await saved(page);
    assert.equal(file.name, "labels-wpkh-d34db33f-84-0-1.jsonl");
    assert.ok((await page.innerText("#next [data-to=trezor]")).includes(file.name) && (await page.innerText("#next [data-to=trezor]")).includes("Open the account Bitcoin #2, then Details."));
    assert.equal(file.text, byProgram({ "a.jsonl": files["a.jsonl"] }, "trezor", "--only", "wpkh([d34db33f/84h/0h/1h])"));
    // What doesn't say where it is from comes along, and the choice outlives one more file.
    await give(page, { "b.json": files["b.json"] });
    assert.ok((await page.innerText("#only-line")).includes("1 label doesn’t say where it is from and comes along too."));
    file = await saved(page);
    assert.equal(file.text, byProgram(files, "trezor", "--only", "wpkh([d34db33f/84h/0h/1h])"));
    assert.equal(file.text.split("\n").length - 1, 3);
    await page.selectOption("#only", "");
    assert.equal((await saved(page)).name, "labels.jsonl");
    await page.click('#files [aria-label="Close a.jsonl"]');
    assert.equal(await page.isVisible("#only-line"), false);
  });

  await test("a label from a file that is opened after an edit isn't lost", async () => {
    const page = await open();
    const odd = `my "old" one's.json`;
    await give(page, { [odd]: JSON.stringify({ [TXID]: "Rent" }) });
    await page.fill("#rows .tag input", "Rent, May");
    await page.press("#rows .tag input", "Tab");
    await page.waitForSelector("#rows [data-part=undo]");
    await give(page, { "b.json": JSON.stringify({ [TXID]: "Food for Dave" }) });
    assert.deepEqual(await filters(page), ["All 1", "Worth a look 1"]);
    assert.deepEqual(await page.$$eval("#rows .choice", (choices) => choices.map((choice) => [choice.innerText.replace("\n", " | "), choice.getAttribute("aria-pressed")])), [
      ["Rent, May | yours", "false"], [`Rent | in ${odd}`, "false"], ["Food for Dave | in b.json", "false"], ["Rent / Food for Dave | keep both", "false"],
    ]);
    await page.click("#rows .choice >> nth=0");
    await page.waitForSelector('#rows .choice[aria-pressed="true"]');
    assert.deepEqual(await filters(page), ["All 1"]);
    assert.ok((await saved(page)).text.includes("Rent, May"));
    await page.click("#rows .choice >> nth=1");
    await page.waitForFunction(() => document.querySelector("#rows .tag input").value === "Rent");
    assert.deepEqual(page.said, []);
  });

  await test("no file can hold it up for long", async () => {
    const page = await open();
    const id = (n) => n.toString(16).padStart(64, "0");
    const slow = {
      "key.jsonl": JSON.stringify({ type: "xpub", ref: `xpub${"a".repeat(300000)}`, label: "x" }),
      "key.csv": `Txid,Label\nxpub${"a".repeat(300000)},x\n`,
      "names.jsonl": JSON.stringify(Object.fromEntries([["type", "tx"], ["ref", TXID], ["label", "x"], ...Array.from({ length: 100000 }, (_, n) => [`p${n}`, n])])),
      "labels.jsonl": Array.from({ length: 60000 }, (_, n) => JSON.stringify({ type: "tx", ref: TXID, label: `Label ${n}` })).join("\n"),
      "wallets.jsonl": Array.from({ length: 30000 }, (_, n) => JSON.stringify({ type: "tx", ref: TXID, label: "x", origin: `wpkh([${n.toString(16).padStart(8, "0")}/84h/0h/0h])` })).join("\n"),
      "zeros.json": `[${"0,".repeat(9e6)}0]`,
      "deep.json": "[".repeat(2e6),
      "commas.csv": ",".repeat(8e6),
      "marks.csv": `Txid,Label\n${'"'.repeat(5e6)}`,
      "ids.json": JSON.stringify(Object.fromEntries(Array.from({ length: 60000 }, (_, n) => [id(n), `Label ${n}`]))),
    };
    for (const [name, text] of Object.entries(slow)) {
      const start = Date.now();
      await give(page, { [name]: text });
      const took = Date.now() - start;
      await page.click("#files .close");
      await page.waitForFunction(() => document.querySelectorAll("#files > li").length === 0);
      const all = Date.now() - start;
      if (process.env.TIMES) console.log(`     ${name}: ${took} ms to open, ${all} ms with closing`);
      assert.ok(took < 8000, `${name} took ${took} ms`);
    }
    assert.equal(await page.isVisible("#broken"), false);
    assert.deepEqual(page.said, []);
  });

  await test("the steps after saving go once the saved file is out of date", async () => {
    const page = await open();
    const steps = () => page.isVisible("#next");
    await give(page, { "a.json": JSON.stringify({ [TXID]: "Rent", [ADDRESS]: "Dave" }), "mine.csv": `Txid,Label,Comment\n${"b".repeat(64)},Food,Lunch\n` });
    for (const does of [
      () => page.fill("#rows .tag input", "Rent for May").then(() => page.press("#rows .tag input", "Tab")),
      () => page.click("#rows .row:nth-child(2) [data-part=leave]"),
      () => page.selectOption('[data-part="label"]', { label: "Comment" }),
      () => page.click('#files [aria-label="Close a.json"]'),
    ]) {
      await saved(page);
      assert.equal(await steps(), true);
      await does();
      await page.waitForTimeout(60);
      assert.equal(await steps(), false);
    }
    // A save right after typing is one of what was typed.
    await page.fill("#rows .tag input", "Supper");
    assert.ok((await saved(page)).text.includes("Supper"));
    await page.waitForTimeout(60);
    assert.equal(await steps(), true);
  });

  await test("asks before it closes a file with changes in it, and only then", async () => {
    const page = await open();
    const close = (name) => page.click(`#files [aria-label="Close ${name}"]`);
    const files = () => page.locator("#files > li").count();
    await give(page, { "a.json": JSON.stringify({ [TXID]: "Rent", [ADDRESS]: "Dave" }), "b.json": JSON.stringify({ [TXID]: "Rent" }), "c.json": JSON.stringify({ [`${TXID}:1`]: "Food" }) });
    await page.fill("#rows .row:nth-child(2) input", "Dave pays back");
    page.answer = false;
    await close("a.json");
    assert.deepEqual([page.questions.splice(0), await files()], [["Close a.json? What you changed for 1 label of it is lost then."], 3]);
    assert.deepEqual(await labels(page), ["Rent", "Dave pays back", "Food"]);
    await page.click("#rows [data-part=undo]");
    await close("c.json");
    assert.deepEqual([page.questions.splice(0), await files()], [[], 2]);
    // A change to a label that another open file has too isn't lost.
    await page.fill("#rows .row:nth-child(1) input", "Rent for May");
    await close("a.json");
    assert.deepEqual([page.questions.splice(0), await files(), await labels(page)], [[], 1, ["Rent for May"]]);
    page.answer = true;
    await close("b.json");
    assert.deepEqual([page.questions.length, await files()], [1, 0]);
  });

  await test("Undo pressed again and again leaves nothing out", async () => {
    const page = await open();
    await give(page, { "a.json": JSON.stringify({ [TXID]: "Rent", [ADDRESS]: "Dave" }) });
    await page.fill("#rows .tag input", "Rent for May");
    await page.press("#rows .tag input", "Tab");
    await page.focus("#rows [data-part=undo]");
    for (let n = 0; n < 3; n++) {
      await page.keyboard.press("Enter");
      await page.waitForTimeout(60);
    }
    assert.deepEqual([await labels(page), await filters(page)], [["Rent", "Dave"], ["All 2"]]);
  });

  await test("the remark above the list keeps up with the wallet and with what is settled", async () => {
    const page = await open();
    const found = () => page.innerText("#found");
    const account = (n) => `wpkh([d34db33f/84h/0h/${n}h])`;
    await give(page, { "two.jsonl": [0, 1].map((n) => JSON.stringify({ type: "output", ref: `${TXID}:${n}`, label: `Coin ${n}`, origin: account(n) })).join("\n"), "old.json": JSON.stringify({ [`${TXID}:1`]: "Old coin" }) });
    await page.check("input[value=bitbox]");
    await page.click("#manifest [aria-label*='labels on coins']");
    assert.ok((await found()).endsWith("The BitBoxApp doesn’t take in labels on coins."));
    await page.check("input[value=safe]");
    assert.ok((await found()).endsWith("Bitcoin Safe doesn’t take in labels on coins."), await found());
    // The entries that a remark in the count is about are there, whichever it is.
    await page.check("input[value=trezor]");
    await page.selectOption("#only", account(0));
    await page.click("#manifest [aria-label*='label of the other wallet is left out']");
    assert.deepEqual([await labels(page), (await filters(page)).at(-1)], [["Old coin"], "This remark 1"]);
    // Two of many are settled.
    const more = await open();
    const id = (n) => n.toString(16).padStart(64, "0");
    const all = (word) => JSON.stringify(Object.fromEntries(Array.from({ length: 70 }, (_, n) => [id(n + 1), `${word} ${n}`])));
    await give(more, { "one.json": all("One"), "two.json": all("Two") });
    await more.click("#filters [data-filter=look]");
    assert.equal(await more.innerText("#found"), "70 entries, 10 not shown yet.");
    for (const n of [1, 2]) await more.click(`#rows .row:nth-child(${n}) [data-part=choice-0]`);
    await more.waitForTimeout(60);
    assert.equal(await more.innerText("#found"), "68 entries, 10 not shown yet.");
    // A short number is looked for in the labels, since nearly every ID has it.
    await more.fill("#query", "one 6");
    await more.waitForFunction(() => document.querySelector("#found").textContent === "16 entries found.");
  });

  await test("finds, shows more and closes", async () => {
    const page = await open();
    const many = Array.from({ length: 1500 }, (_, n) => JSON.stringify({ type: "output", ref: `${TXID}:${n}`, label: `Label ${n}` })).join("\n");
    await give(page, { "many.jsonl": many, "one.json": JSON.stringify({ [ADDRESS]: "Dave" }) });
    assert.equal(await page.innerText("#found"), "1,501 entries, 1,441 not shown yet.");
    await page.click("#more");
    assert.equal((await labels(page)).length, 120);
    assert.equal(await page.evaluate(() => [...document.querySelectorAll("#rows .tag input")].indexOf(document.activeElement)), 60);
    await page.fill("#query", "label 77");
    const wanted = Array.from({ length: 1500 }, (_, n) => String(n)).filter((n) => n.includes("77")).length;
    await page.waitForFunction((wanted) => document.querySelector("#found").textContent === `${wanted} entries found.`, wanted);
    await page.fill("#query", ADDRESS.toUpperCase());
    await page.waitForFunction(() => document.querySelector("#found").textContent === "1 entry found.");
    await page.fill("#query", "nobody");
    await page.waitForFunction(() => document.querySelector("#found").textContent === "Nothing here.");
    await page.fill("#query", "");
    await page.click('#files [aria-label="Close many.jsonl"]');
    assert.deepEqual(await labels(page), ["Dave"]);
    await page.click('#files [aria-label="Close one.json"]');
    assert.equal(await page.isVisible("#step-check"), false);
  });

  await test("the keyboard goes on where the page went", async () => {
    const page = await open();
    await page.focus("#example");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => document.activeElement.id === "check-labels");
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => document.activeElement.dataset.filter), "all");
  });

  await test("warns before unsaved work is lost, and only then", async () => {
    const page = await open();
    let asked = 0;
    page.on("dialog", (dialog) => {
      asked += 1;
      dialog.accept();
    });
    await page.click("#example");
    await page.waitForSelector("#rows .row");
    await page.reload();
    assert.equal(asked, 0);
    await page.waitForSelector("#ferry.ready");
    await page.click("#example");
    await page.click("#rows .row:nth-child(1) [data-part=leave]");
    await page.waitForSelector("#rows .row:nth-child(1).out");
    await page.reload();
    assert.equal(asked, 1);
  });

  await test("the one-file copy does the same from the disk, without a network", async () => {
    const copy = path.join(work, "label-ferry.html");
    fs.copyFileSync(path.join(site, "label-ferry.html"), copy);
    const page = await open({ offline: true }, `file://${copy}`);
    assert.deepEqual(page.asked, [`file://${copy}`]);
    await give(page, example);
    assert.equal((await saved(page)).text, byProgram(example, "sparrow"));
    assert.equal(await page.evaluate(() => fetch("https://example.org/").then(() => "went", () => "refused")), "refused");
    assert.ok(page.said.every((line) => line.includes("Content Security Policy") || line.includes("Refused to connect")), page.said.join("\n"));
    await picture(page, "copy");
  });

  await test("fits a phone, in the dark too", async () => {
    for (const [name, options] of [["phone", { viewport: { width: 375, height: 800 }, hasTouch: true, isMobile: true }], ["phone-dark", { viewport: { width: 375, height: 800 }, hasTouch: true, isMobile: true, colorScheme: "dark" }], ["dark", { colorScheme: "dark" }], ["narrow", { viewport: { width: 320, height: 700 } }]]) {
      const page = await open(options);
      await page.click("#example");
      await page.waitForSelector("#rows .row");
      await saved(page);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true, name);
      await picture(page, name);
    }
    // Long names of files and accounts, and a row with all its buttons.
    for (const width of [320, 360, 390]) {
      const page = await open({ viewport: { width, height: 800 }, hasTouch: true, isMobile: true });
      const line = (n) => JSON.stringify({ type: "output", ref: `${TXID}:${n}`, label: `Label ${n}`, spendable: false, origin: `wpkh([d34db33f/84h/0h/${n % 2}h])` });
      await give(page, { "a_very_long_name_of_a_file_with_labels_in_it.jsonl": [0, 1, 2].map(line).join("\n"), "b.json": JSON.stringify({ [`${TXID}:0`]: "Another" }) });
      await page.fill("#rows .tag input", "typed");
      await page.press("#rows .tag input", "Tab");
      await page.waitForSelector("#rows [data-part=undo]");
      const over = await page.evaluate(() => {
        const edge = document.querySelector("#step-check").getBoundingClientRect().right;
        return [document.documentElement.scrollWidth - innerWidth, ...[...document.querySelectorAll("#step-check *")].map((one) => one.getBoundingClientRect().right - edge)].filter((over) => over > 0.5);
      });
      assert.deepEqual(over, [], `${width} px`);
    }
  });

  await browser.close();
  server.close();
  outside.close();
  console.log(`${count} passed${process.exitCode ? ", and some failed" : ""}`);
})();
