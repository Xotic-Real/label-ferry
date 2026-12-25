// Works with the browser module as a person might, in any order: opens and closes files, types labels, chooses, leaves
// out, puts back and undoes. After every step it holds the tool to what it promises:
//
//   - the count adds up, for every wallet;
//   - no label of an open file goes missing without a word: it is in the entry, or it is there to choose, or the person
//     had it in front of them when they last changed that entry;
//   - the same for what the person typed, for as long as a file is open that it was typed for, and the newest of it counts;
//   - as long as nobody has chosen between labels, the entry has them all, and is one to look at;
//   - one wallet has one entry for one thing, however its files write the wallet's name;
//   - no label turns up at anything that it wasn't in a file for or typed for;
//   - what is saved is what the list shows;
//   - the file for one of several wallets has no label that names another one.
//
// Usage: node tools/session_check.js MODULE [ROUNDS] [SEED]
const fs = require("fs");
const assert = require("assert/strict");

const compiled = new WebAssembly.Module(fs.readFileSync(process.argv[2]));
const ROUNDS = Number(process.argv[3] || 300);
let seed = Number(process.argv[4] || 1);
const chance = () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const below = (n) => Math.floor(chance() * n);
const one = (list) => list[below(list.length)];

const encoder = new TextEncoder();
const decoder = new TextDecoder();
const THINGS = [["tx", "a".repeat(64)], ["tx", "b".repeat(64)], ["addr", "bc1q34aq5drpuwy3wgl9lhup9892qp6svr8ldzyy7c"], ["output", `${"a".repeat(64)}:0`]];
const ORIGINS = ["", "", "wpkh([d34db33f/84'/0'/0'])", "wpkh([D34DB33F/84h/0h/0h])", "wpkh([d34db33f/84'/0'/1'])", "wsh(sortedmulti(2,[aaaaaaaa/48h],[bbbbbbbb/48h]))", "wsh(sortedmulti(2,[bbbbbbbb/48'],[aaaaaaaa/48']))"];
const LABELS = ["Rent", "Food", "Gift", "Car", "Flat", "Rent / Food"];
const TARGETS = ["sparrow", "electrum", "bitbox", "keeper", "safe", "bluewallet", "cove", "nunchuk", "specter", "trezor", "standard", "table"];
const NAMES = { transaction: "tx", address: "addr", coin: "output" };

const start = () => {
  const ferry = new WebAssembly.Instance(compiled).exports;
  const give = (bytes) => {
    const at = ferry.room(bytes.length);
    new Uint8Array(ferry.memory.buffer, at, bytes.length).set(bytes);
  };
  const answer = () => JSON.parse(decoder.decode(new Uint8Array(ferry.memory.buffer, ferry.answer_at(), ferry.answer_size())));
  return {
    ask: (request) => (give(encoder.encode(JSON.stringify(request))), ferry.ask(), answer()),
    open: (name, text) => (give(encoder.encode(name + text)), ferry.open(name.length), answer()),
  };
};
const parts = (label) => label.split(" / ").filter(Boolean);
// The labels that a page shows of a row: its own, and those to choose, which a row that is left out has only if there is
// something to decide.
const choices = (row) => (row.skip && !row.later ? [] : row.choices.flatMap((choice) => parts(choice.label)));
const visible = (row) => [...(row.skip ? [] : parts(row.label)), ...choices(row)];
const wallet = (origin) => origin.toLowerCase().replaceAll(/(\d)h/g, "$1'").replace(/\[.*\]/, (keys) => keys.split(/(?<=\]),/).sort().join());

let steps = 0;
for (let round = 0; round < ROUNDS; round += 1) {
  const tool = start();
  let files = [];
  // For each thing: the labels that the person had in front of them at a change to it, and those that they typed or chose.
  const seen = new Map(THINGS.map(([, ref]) => [ref, new Set()]));
  const typed = new Map(THINGS.map(([, ref]) => [ref, new Set()]));
  // What the person typed: for which thing, and the files that it was typed for. The newest is the last.
  let own = [];
  const story = [];
  const rows = (more = {}) => tool.ask({ do: "rows", filter: "all", most: 1000, target: "standard", origin: true, ...more }).rows;
  try {
    for (let step = 0; step < 30; step += 1) {
      const all = rows();
      const what = one(["open", "open", "close", "label", "label", "choose", "skip", "skip", "back", "undo", "settle"]);
      const row = all.length ? one(all) : null;
      if (what === "open" && files.length < 5) {
        const lines = Array.from({ length: 1 + below(4) }, () => {
          const [type, ref] = one(THINGS);
          return { type, ref, label: one(LABELS), origin: one(ORIGINS) };
        });
        const name = `f${step}.jsonl`;
        files.push({ name, lines });
        story.push(`open ${name} ${JSON.stringify(lines)}`);
        tool.open(name, lines.map((line) => JSON.stringify(line)).join("\n"));
      } else if (what === "close" && files.length) {
        const id = below(files.length);
        story.push(`close ${files[id].name}`);
        files.splice(id, 1);
        tool.ask({ do: "close", id });
      } else if (row && ["label", "choose", "skip", "back", "undo", "settle"].includes(what)) {
        const about = { id: row.id, key: row.key };
        const shown = [...parts(row.label), ...choices(row)];
        const places = row.from.split(" and ");
        let done;
        if (what === "label") {
          const label = chance() < 0.15 ? "" : `typed ${step}`;
          story.push(`type '${label}' in ${row.kind} ${row.id} (was '${row.label}')`);
          done = tool.ask({ do: "label", ...about, text: label });
          assert.equal(done.label, label);
          if (label) typed.get(row.ref).add(label);
          own = own.filter((words) => words.ref !== row.ref || !shown.includes(words.label));
          if (label && !places.includes("others")) own.push({ ref: row.ref, label, places });
        } else if (what === "choose" && row.choices.length) {
          const choice = one(row.choices).label;
          story.push(`choose '${choice}' in ${row.id}`);
          done = tool.ask({ do: "label", ...about, text: choice });
          assert.equal(done.label, choice);
          assert.ok(!done.notes.some((note) => note.code === "conflict" || note.code === "later"), "a choice settles it");
          // What was chosen is the person's own from then on, also when its file is closed.
          for (const label of parts(choice)) typed.get(row.ref).add(label);
        } else if (what === "skip" || what === "back") {
          story.push(`${what} ${row.id}`);
          done = tool.ask({ do: "skip", ...about, on: what === "skip" });
          if (what === "skip") assert.equal(done.skip, true);
        } else if (what === "undo") {
          story.push(`undo ${row.id}`);
          done = tool.ask({ do: "undo", ...about });
          assert.equal(done.edited, false);
        } else if (what === "settle" && row.later) {
          story.push(`settle ${row.id}`);
          done = tool.ask(row.skip ? { do: "skip", ...about, on: true } : { do: "label", ...about, text: row.label });
          assert.equal(done.later, false);
        }
        if (done) {
          for (const label of shown) seen.get(row.ref).add(label);
          // What was in front of the person at another change is settled by it.
          if (what !== "label") own = own.filter((words) => words.ref !== row.ref || !shown.includes(words.label));
        }
        // A change to the wrong entry is refused, and changes nothing.
        const other = all.find((candidate) => candidate.key !== row.key);
        if (other) assert.equal(tool.ask({ do: "label", id: other.id, key: row.key, text: "WRONG" }), null);
      }
      steps += 1;

      // ---- What has to be true now.
      const now = rows();
      for (const target of [one(TARGETS), one(TARGETS)]) {
        const count = tool.ask({ do: "preview", target, only: chance() < 0.3 ? ORIGINS[2 + below(3)] : "" });
        assert.equal(count.read, count.unreadable + count.blank + count.joined + count.skipped + count.no_place + count.saved, `${target}: the count`);
        assert.equal(count.read, files.reduce((sum, file) => sum + file.lines.length, 0));
      }
      for (const file of files) {
        for (const line of file.lines) {
          const about = now.filter((candidate) => candidate.ref === line.ref && NAMES[candidate.kind] === line.type);
          assert.ok(about.length > 0, `nothing is there for ${line.ref}`);
          for (const label of parts(line.label)) {
            const there = about.some((candidate) => visible(candidate).includes(label));
            assert.ok(there || seen.get(line.ref).has(label), `'${label}' of ${file.name} is gone without a word`);
          }
        }
      }
      const look = new Set(rows({ filter: "look" }).map((candidate) => candidate.id));
      for (const candidate of now) {
        if (!candidate.edited) for (const label of choices(candidate)) assert.ok(parts(candidate.label).includes(label), `'${label}' is there to choose and not in the entry`);
        const open = candidate.later || (!candidate.edited && candidate.choices.length > 0) || candidate.choices.some((choice) => choice.from === "typed by you");
        assert.equal(look.has(candidate.id), open, `${candidate.kind} ${candidate.id} is ${open ? "not " : ""}among those to look at`);
      }
      const names = new Set(files.map((file) => file.name));
      const newest = new Map();
      for (const words of own.filter((words) => words.places.some((name) => names.has(name)))) {
        assert.ok(now.some((candidate) => candidate.ref === words.ref && visible(candidate).includes(words.label)), `'${words.label}', which was typed, is gone without a word`);
        newest.set(words.ref, words);
      }
      for (const words of newest.values()) assert.ok(now.some((candidate) => candidate.ref === words.ref && (candidate.label === words.label || (candidate.later && visible(candidate).includes(words.label)))), `'${words.label}' was typed last and isn't the label`);
      const entries = now.map((candidate) => `${candidate.kind} ${candidate.ref} ${wallet(candidate.origin)}`);
      assert.equal(new Set(entries).size, entries.length, "one wallet has two entries for one thing");
      for (const candidate of now) {
        const known = new Set(files.flatMap((file) => file.lines).filter((line) => line.ref === candidate.ref && line.type === NAMES[candidate.kind]).flatMap((line) => parts(line.label)));
        for (const label of [...parts(candidate.label), ...candidate.choices.flatMap((choice) => parts(choice.label))]) {
          assert.ok(known.has(label) || typed.get(candidate.ref).has(label), `'${label}' isn't about ${candidate.ref}`);
        }
      }
      const saved = tool.ask({ do: "save", target: "standard", origin: true }).text.split("\n").filter(Boolean).map((line) => JSON.parse(line));
      assert.deepEqual(saved.map((line) => [line.type, line.ref, line.label, line.origin || ""]), now.filter((candidate) => !candidate.skip).map((candidate) => [NAMES[candidate.kind], candidate.ref, candidate.label, candidate.origin]));
      const only = ORIGINS[4];
      const part = tool.ask({ do: "save", target: "standard", origin: true, only }).text.split("\n").filter(Boolean).map((line) => JSON.parse(line));
      assert.ok(part.every((line) => !line.origin || line.origin === only), "a label that names another wallet is in the file for one");
    }
  } catch (error) {
    console.error(`round ${round}: ${error.message}\n  ${story.join("\n  ")}`);
    process.exit(1);
  }
}
console.log(`${ROUNDS} sessions with ${steps} steps, and no label went missing or astray without a word`);
