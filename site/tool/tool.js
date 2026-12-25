"use strict";
// The page's own part of the label tool. It shows what the WebAssembly module works out and passes on what a
// person does. It keeps nothing in the browser, and the page's policy stops it from connecting to anything.
(() => {
  const MODULE = "{{module}}";
  const EXAMPLES = {{examples}};
  const PAGE = 60;
  const LIMIT = 20;

  const $ = (id) => document.getElementById(id);
  // Makes an element. Whatever comes from a file goes in as text, never as markup.
  const make = (tag, set, ...inside) => {
    const made = document.createElement(tag);
    for (const [name, value] of Object.entries(set || {})) {
      if (name.startsWith("on")) made.addEventListener(name.slice(2), value);
      else if (value === true) made.setAttribute(name, "");
      else if (value !== false && value !== null && value !== undefined) made.setAttribute(name, value);
    }
    made.append(...inside.filter((part) => part !== null && part !== undefined));
    return made;
  };
  // The module writes plain apostrophes, as a report in plain text has them.
  const curly = (words) => words.replaceAll("'", "’");
  const many = (number, one, more) => `${number.toLocaleString("en-AU")} ${number === 1 ? one : more}`;

  let ferry;
  let overview;
  let filter = "all";
  // With the filter "why": the reason that the entries have, with its words.
  let why = null;
  let shown = 0;
  let last = null;
  let target = "sparrow";
  let chosen = false;
  let unsaved = false;
  // How many entries can't come along to the wallet that is chosen.
  let stuck = 0;
  // What the module knows of each wallet, by its key.
  let wallets;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();

  const give = (bytes) => {
    const at = ferry.room(bytes.length);
    new Uint8Array(ferry.memory.buffer, at, bytes.length).set(bytes);
  };
  const answer = () => JSON.parse(decoder.decode(new Uint8Array(ferry.memory.buffer, ferry.answer_at(), ferry.answer_size())));
  // Once the module has failed, nothing that it holds can be relied on.
  const call = (run) => {
    try {
      run();
      return answer();
    } catch (why) {
      say(make("p", {}, make("b", {}, "The tool had to stop."), " A file was too much for it, or it has a fault. Reload this page and open your files again, one at a time, to see which one it is. Your files themselves are as they were."));
      $("broken").scrollIntoView({ block: "center" });
      throw why;
    }
  };
  const ask = (request) => call(() => {
    give(encoder.encode(JSON.stringify(request)));
    ferry.ask();
  });
  const openBytes = (name, bytes) => {
    const title = encoder.encode(name);
    const all = new Uint8Array(title.length + bytes.length);
    all.set(title);
    all.set(bytes, title.length);
    overview = call(() => {
      give(all);
      ferry.open(title.length);
    });
  };

  // ---- Drawing

  // A browser forgets a click on something that was replaced between the press and the release. So nothing is
  // drawn again while a button is held down.
  let held = false;
  const waiting = new Set();
  const draw = (...what) => {
    for (const each of what) waiting.add(each);
    setTimeout(() => {
      if (held) return;
      const all = [...waiting];
      waiting.clear();
      for (const each of all) each();
    });
  };
  const release = () => {
    held = false;
    draw();
  };

  // ---- Files

  const columnChoice = (file, id) => {
    const { names, label, reference } = file.columns;
    const select = (name, chosen, first) => {
      const list = make("select", { onchange: () => chooseColumns(id, box) });
      list.dataset.part = name;
      if (first) list.append(make("option", { value: "", selected: chosen === null }, first));
      names.forEach((title, at) => list.append(make("option", { value: at, selected: at === chosen }, title)));
      return list;
    };
    const box = make(
      "p",
      { class: "columns" },
      make("label", {}, "The labels are in ", select("label", label, label === null ? "choose a column" : null)),
      " ",
      make("label", {}, "and belong to ", select("reference", reference, "whatever the tool finds")),
    );
    return box;
  };

  const chooseColumns = (id, box) => {
    const at = (part) => {
      const value = box.querySelector(`[data-part=${part}]`).value;
      return value === "" ? null : Number(value);
    };
    const had = document.activeElement?.dataset.part;
    overview = ask({ do: "columns", id, label: at("label"), reference: at("reference") });
    everything();
    // With the arrow keys, each press is a choice, and the next press should find the same list.
    if (had) $("files").children[id]?.querySelector(`select[data-part=${had}]`)?.focus();
  };

  const problemList = (file) => {
    const list = make("ul", {});
    const some = file.problems.slice(0, 200);
    for (const problem of some) {
      list.append(make("li", {}, make("b", {}, `${file.unit} ${problem.place}: `), curly(problem.why), make("code", {}, problem.text)));
    }
    if (file.unreadable > some.length) list.append(make("li", {}, `and ${many(file.unreadable - some.length, "more", "more")}`));
    return make("details", {}, make("summary", {}, `${many(file.unreadable, "entry", "entries")} that couldn’t be read`), list);
  };

  // A file. One that has just been opened is read out if something is wrong with it.
  const fileItem = (file, id, fresh) => {
    const close = make("button", { type: "button", class: "close", "aria-label": `Close ${file.name}`, title: "Close this file", onclick: () => {
      // What was typed a moment ago counts too.
      const { changes } = ask({ do: "overview" }).files[id];
      if (changes && !confirm(`Close ${file.name}? What you changed for ${many(changes, "label", "labels")} of it is lost then.`)) return;
      overview = ask({ do: "close", id });
      everything();
      $("pick").focus();
    } }, "×");
    if (file.secret) {
      const [what, todo] = file.secret.map(curly);
      return make("li", { class: "file bad stop", role: fresh ? "alert" : null, tabindex: "-1" }, make("p", {}, make("b", {}, file.name), ` ${what}`), make("p", {}, todo), close);
    }
    const asks = file.columns && file.columns.label === null;
    const item = make("li", { class: file.refused && !asks ? "file bad stop" : asks ? "file stop" : "file", role: fresh && file.refused ? "alert" : null, tabindex: "-1" }, make("p", {}, make("b", {}, file.name), ": ", curly(file.sentence)), close);
    for (const note of file.notes) item.append(make("p", { class: "small" }, curly(note)));
    if (file.columns) item.append(columnChoice(file, id));
    if (file.problems.length) item.append(problemList(file));
    return item;
  };

  const files = (known) => $("files").replaceChildren(...overview.files.map((file, id) => fileItem(file, id, id >= known)));

  // ---- Labels

  const FILTERS = [
    ["all", "All", () => overview.total],
    ["look", "Worth a look", () => overview.look],
    ["fixed", "Put right", () => overview.fixed],
    ["frozen", "Frozen", () => overview.frozen],
    ["skipped", "Left out", () => overview.skipped],
    ["behind", "Can’t come along", () => stuck],
    ["why", "This remark", () => why?.count ?? 0],
  ];
  // The last two depend on the wallet that is chosen, so they are only there once a person has asked for them.
  const isAboutTheFile = () => filter === "behind" || filter === "why";
  const isOffered = (name, count) => name === "all" || name === filter || (name !== "behind" && name !== "why" && count > 0);
  // Shows the entries that a line of the count is about.
  const show = (name, reason) => {
    filter = name;
    why = reason;
    $("query").value = "";
    filters();
    rows(true);
    $("step-check").scrollIntoView();
    $("filters").querySelector(`[data-filter=${name}]`).focus({ preventScroll: true });
  };

  const filters = () => {
    const had = document.activeElement?.dataset.filter;
    $("filters").replaceChildren(
      ...FILTERS.filter(([name, , count]) => isOffered(name, count())).map(([name, title, count]) =>
        make("button", { type: "button", class: "filter", "data-filter": name, "aria-pressed": String(filter === name), onclick: () => {
          filter = name;
          filters();
          rows(true);
        } }, title, " ", make("span", { class: "count" }, count().toLocaleString("en-AU")))),
    );
    if (had) $("filters").querySelector(`[data-filter=${had}]`)?.focus();
  };

  // The numbers of the rows that a person has changed since the last time that they were drawn. With another file
  // open or closed, a number means another row, and then the whole list is drawn anew.
  const changed = new Set();
  const redraw = () => {
    overview = ask({ do: "overview" });
    for (const id of changed) {
      const old = $(`row-${id}`);
      const row = old && ask({ ...request("row"), id });
      if (!row) continue;
      // The browser may be on its way to the next field, and what has the focus by now keeps it.
      const had = old.contains(document.activeElement) ? document.activeElement.dataset.part : null;
      const made = rowItem(row);
      old.replaceWith(made);
      // After Undo, the same key pressed again shouldn't leave the label out.
      const to = had === "undo" ? "label" : had;
      if (to) (made.querySelector(`[data-part=${to}]:not([disabled])`) || made.querySelector("[data-part=leave]")).focus();
    }
    changed.clear();
    manifest();
    filters();
    // Some of the rows may not belong in the list any more.
    if ($("found").textContent) tell(ask({ ...request("rows"), query: $("query").value, after: last, most: 0 }));
  };
  const change = (row, what) => {
    // The steps are for the file that was saved, and that one doesn't have the change.
    $("next").hidden = true;
    // The key says which entry is meant, and the module refuses a change to any other.
    if (!ask({ ...request(what.do), ...what, id: row.id, key: row.key })) {
      overview = ask({ do: "overview" });
      return everything();
    }
    unsaved = true;
    changed.add(row.id);
    draw(redraw);
  };

  const conflict = (row) => {
    const labels = row.choices.map((choice) => choice.label);
    const settled = row.edited && !row.later && !row.skip;
    const button = (label, from, part, what) =>
      make("button", { type: "button", class: "choice", "data-part": `choice-${part}`, "aria-pressed": String(settled && row.label === label), onclick: () => change(row, what || { do: "label", text: label }) },
        make("b", {}, label), make("span", {}, from));
    const all = row.together || `${row.label} / ${labels[0]}`;
    const own = row.edited && row.label && row.label !== all && !labels.includes(row.label);
    return make("div", { class: "choices", role: "group", "aria-label": "Choose a label" },
      own && !row.skip ? button(row.label, "yours", "own") : null,
      ...row.choices.map((choice, n) => button(choice.label, choice.from.startsWith("typed") ? choice.from : `in ${choice.from}`, n)),
      row.more_choices ? make("span", { class: "small" }, `and ${many(row.more_choices, "more label", "more labels")}`) : null,
      row.skip ? button("Leave it out", "as before", "out", { do: "skip", on: true }) : row.more_choices || all === labels[0] ? null : button(all, labels.length > 2 ? "keep them all" : "keep both", "both"));
  };

  const rowItem = (row) => {
    const what = `${row.kind} ${row.ref}`;
    const input = make("input", { type: "text", "data-part": "label", value: row.label, "aria-label": `Label of ${what}`, spellcheck: "false", autocomplete: "off", disabled: row.skip, placeholder: "no label",
      onchange: (event) => change(row, { do: "label", text: event.target.value }),
      onkeydown: (event) => {
        if (event.key !== "Enter") return;
        event.preventDefault();
        const inputs = [...document.querySelectorAll("#rows .tag input:not([disabled])")];
        const next = inputs[inputs.indexOf(event.target) + 1];
        event.target.blur();
        next?.focus();
      } });
    const copy = make("button", { type: "button", class: "ref", "data-part": "ref", title: `${row.ref}\nCopy it`, "aria-label": `Copy ${row.ref}`, onclick: () => {
      navigator.clipboard?.writeText(row.ref).then(() => {
        copy.dataset.copied = "";
        setTimeout(() => delete copy.dataset.copied, 1200);
      }, () => {});
    } }, row.short);
    // Where a label is from matters only if there is more than one place.
    const from = overview.files.filter((file) => file.labels > 0).length > 1 ? make("span", { class: "where" }, `from ${row.from}`) : null;
    const wallet = overview.origins.length > 1 && row.origin ? make("span", { class: "where" }, row.origin) : null;
    const item = make("li", { id: `row-${row.id}`, class: row.skip ? "row out" : "row" },
      make("p", { class: "about" }, make("span", { class: "kind" }, row.kind), " ", copy, row.frozen ? make("span", { class: "frozen" }, "frozen") : null, from, wallet),
      make("p", { class: "tag" }, input),
      make("p", { class: "do" },
        row.edited && !row.skip ? make("button", { type: "button", class: "link", "data-part": "undo", "aria-label": `Undo the change to ${what}`, onclick: () => change(row, { do: "undo" }) }, "Undo") : null,
        make("button", { type: "button", class: "link", "data-part": "leave", "aria-label": `${row.skip ? "Put back" : "Leave out"} ${what}`, onclick: () => change(row, row.skip ? { do: row.label ? "skip" : "undo", on: false } : { do: "skip", on: true }) }, row.skip ? "Put back" : "Leave out")));
    // What is left out has nothing more to say, unless something new has come for it.
    const said = row.skip ? row.notes.filter((note) => note.code === "later-out") : row.notes;
    item.append(...said.map((note) => make("p", { class: `note ${note.weight}` }, curly(note.words))));
    if (row.choices.length && (!row.skip || row.later)) item.append(conflict(row));
    return item;
  };

  // Says how many entries the list has, and what they have in common.
  const tell = ({ found, left }) => {
    const query = $("query").value;
    const number = `${many(found, "entry", "entries")}${query ? " found" : ""}${left ? `, ${left.toLocaleString("en-AU")} not shown yet` : ""}.`;
    $("more").hidden = left === 0;
    $("more").textContent = `Show ${Math.min(PAGE, left)} more`;
    $("found").textContent = found === 0 ? (shown ? "Nothing is left here." : "Nothing here.") : filter === "why" ? `${number} ${curly(why.words)}` : query || left ? number : "";
  };

  const rows = (again) => {
    if (again) {
      shown = 0;
      last = null;
      changed.clear();
      $("rows").replaceChildren();
    }
    const query = $("query").value;
    // It goes on after the last row, and not after so many of them: what was settled since is no longer in the list.
    const { found, left, rows: list } = ask({ ...request("rows"), query, after: last, most: PAGE });
    shown += list.length;
    if (list.length) last = list[list.length - 1].id;
    $("rows").append(...list.map(rowItem));
    tell({ found, left });
  };

  // ---- Saving

  // Which wallet's labels are wanted, by the note that they have, or nothing for all of them.
  const only = () => (overview.origins.length > 1 ? $("only").value : "");
  const request = (what) => ({ do: what, target, only: only(), origin: $("origin").checked && !only(), filter, why: why?.code });

  const onlyList = () => {
    const had = $("only").value;
    $("only").replaceChildren(
      make("option", { value: "" }, `all ${overview.origins.length} wallets or accounts`),
      ...overview.origins.map(({ note, count }) => make("option", { value: note, selected: note === had }, `${note}, ${many(count, "entry", "entries")}`)));
  };

  // What Trezor Suite calls the account that a note such as wpkh([d34db33f/84'/0'/1']) is about, or nothing.
  const inSuite = (note) => {
    const path = /^[^[]*\[[0-9a-f]{8}\/(\d+)['h]\/\d+['h]\/(\d+)['h]\]/i.exec(note);
    const kind = path && { 84: "", 86: ", under Taproot", 49: ", under Legacy SegWit", 44: ", under Legacy" }[path[1]];
    return typeof kind === "string" ? `Bitcoin #${Number(path[2]) + 1}${kind}` : "";
  };

  // A person has changed what the file is for.
  const retarget = () => {
    $("next").hidden = true;
    manifest();
    if (!isAboutTheFile()) return;
    // The remark can be one that isn't made for the other wallet.
    if (filter === "why" ? !why.count : !stuck) filter = "all";
    filters();
    rows(true);
  };

  let preview;
  const manifest = () => {
    preview = ask(request("preview"));
    // The same remark has other words for another wallet.
    if (why) why = { count: 0, ...why, ...(preview.behind.concat(preview.changed).find((reason) => reason.code === why.code) ?? { count: 0 }) };
    $("only-line").hidden = overview.origins.length < 2;
    const suite = target === "trezor" && inSuite(only());
    $("only-words").textContent = only()
      ? [
          suite ? `In Trezor Suite this is the account ${suite}, unless you gave it another name.` : "",
          preview.unnamed ? `${many(preview.unnamed, "label doesn’t say where it is from and comes", "labels don’t say where they are from and come")} along too.` : "",
        ].join(" ").trim()
      : target === "trezor" ? "Trezor Suite puts every label into the account that is open. So choose one account here, save its file, and do the same for the next." : "";
    const wanted = wallets[target].origin && overview.named > 0 && !only();
    $("origin-line").hidden = !wanted;
    if (wanted) {
      const from = overview.origins.length;
      const skips = `${target === "standard" ? "Some wallets skip" : `${wallets[target].name} skips`} each label whose note names other keys or another kind of address, mostly without saying so`;
      $("origin-words").textContent = from > 1
        ? `Keep the note of which wallet each label came from. Yours come from ${from} wallets, and the note keeps them apart. But ${skips}: untick this if your new wallet differs from the old one in either.`
        : `Keep the note of which wallet these labels came from. You don’t need it: ${skips}.`;
    }
    const line = (sign, number, words, ...more) => make("tr", {}, make("td", { class: "sign" }, sign), make("td", { class: "number" }, number.toLocaleString("en-AU")), make("td", {}, words, ...more));
    const reasons = (list) => list.length ? make("ul", {}, ...list.map((reason) => make("li", {}, `${reason.count.toLocaleString("en-AU")}: ${curly(reason.words)} `,
      make("button", { type: "button", class: "link", "aria-label": `Show these: ${curly(reason.words)}`, onclick: () => show("why", reason) }, "Show")))) : null;
    const body = make("tbody", {}, line("", preview.read, preview.read === 1 ? "entry read" : "entries read"));
    if (preview.unreadable) body.append(line("−", preview.unreadable, "couldn’t be read"));
    if (preview.blank) body.append(line("−", preview.blank, "had no label"));
    if (preview.joined) body.append(line("−", preview.joined, "about the same thing as another entry, and one with it now"));
    if (preview.skipped) body.append(line("−", preview.skipped, "left out by you"));
    stuck = preview.no_place;
    if (stuck) {
      const left = make("button", { type: "button", class: "link", onclick: () => show("behind", null) }, "Show them");
      body.append(line("−", preview.no_place, "that can’t come along. ", left, reasons(preview.behind.filter((reason) => reason.code !== "skipped"))));
    }
    const total = line("=", preview.saved, `in ${preview.name}, for ${preview.wallet}`, reasons(preview.changed));
    total.className = "total";
    $("manifest").replaceChildren(make("table", {}, make("caption", {}, "Every entry accounted for"), body, make("tfoot", {}, total)));
    $("status").textContent = `${many(preview.saved, "entry", "entries")} in ${preview.name}`;
    $("save").textContent = `Save ${preview.name}`;
    $("save").disabled = preview.saved === 0;
    $("report").disabled = preview.read === 0;
  };

  const download = (name, text, kind) => {
    const link = make("a", { href: URL.createObjectURL(new Blob([text], { type: kind })), download: name });
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  };

  const save = () => {
    const saved = ask(request("save"));
    download(saved.name, saved.text, target === "table" ? "text/csv" : "application/json");
    unsaved = false;
    for (const steps of document.querySelectorAll("#next .to")) {
      steps.hidden = steps.dataset.to !== target;
      if (!steps.hidden) for (const name of steps.querySelectorAll("code")) name.textContent = saved.name;
    }
    const suite = target === "trezor" && inSuite(only());
    $("account").textContent = suite ? `the account ${suite}` : "the account that the labels are from";
    $("next").hidden = false;
    $("next").focus({ preventScroll: true });
    $("next").scrollIntoView({ block: "nearest" });
  };

  // ---- The page as a whole

  const say = (...lines) => {
    $("broken").hidden = lines.length === 0;
    $("broken").replaceChildren(...lines);
  };

  // Draws everything again. `known` is how many of the files were there before.
  const everything = (known = Infinity) => {
    $("next").hidden = true;
    files(known);
    const any = overview.total > 0;
    if (!chosen) $("origin").checked = overview.keep_origin;
    $("step-check").hidden = !any;
    $("step-save").hidden = !any;
    $("ferry").classList.toggle("busy", overview.files.length > 0);
    onlyList();
    if (any) manifest();
    if (!FILTERS.some(([name, , count]) => name === filter && count() > 0)) filter = "all";
    if (!any) return;
    filters();
    rows(true);
  };

  const openFiles = async (list) => {
    const known = overview.files.length;
    const left = [];
    const leave = (file, why) => left.push(make("p", {}, make("b", {}, make("bdi", {}, file.name)), why));
    for (const file of list) {
      let bytes = null;
      if (file.size > LIMIT * 1e6) {
        leave(file, ` is over ${LIMIT} MB, far more than any file of labels, so it wasn’t opened.`);
        continue;
      }
      try {
        bytes = new Uint8Array(await file.arrayBuffer());
      } catch {
        leave(file, " couldn’t be read. If it is a folder, open the files in it instead.");
        continue;
      }
      openBytes(file.name, bytes);
    }
    say(...left);
    everything(known);
    // What a person has to know or do comes before the labels.
    const stop = [...$("files").children].slice(known).find((item) => item.classList.contains("stop"));
    const to = left.length ? $("broken") : stop || (overview.total ? $("check-labels") : null);
    if (!to) return;
    (to.id === "check-labels" ? $("step-check") : to).scrollIntoView({ block: to.id === "check-labels" ? "start" : "center" });
    // The next press of the Tab key goes on from there.
    to.focus({ preventScroll: true });
  };

  const start = async () => {
    const bytes = Uint8Array.from(atob(MODULE), (character) => character.charCodeAt(0));
    ferry = (await WebAssembly.instantiate(bytes)).instance.exports;
    overview = ask({ do: "overview" });
    wallets = Object.fromEntries(ask({ do: "wallets" }).map((wallet) => [wallet.key, wallet]));

    $("pick").addEventListener("change", (event) => {
      openFiles([...event.target.files]).finally(() => (event.target.value = ""));
    });
    $("paste").addEventListener("click", () => {
      const open = $("paste-box").hidden;
      $("paste-box").hidden = !open;
      $("paste").setAttribute("aria-expanded", String(open));
      if (open) $("paste-text").focus();
    });
    $("paste-open").addEventListener("click", () => {
      const text = $("paste-text").value;
      $("paste-text").value = "";
      if (!text.trim()) return;
      $("paste").click();
      openFiles([new File([text], "Pasted text")]);
    });
    $("example").addEventListener("click", () => openFiles(EXAMPLES.map(([name, text]) => new File([text], name))));
    let timer;
    const search = () => rows(true);
    $("query").addEventListener("input", () => {
      clearTimeout(timer);
      timer = setTimeout(() => draw(search), 150);
    });
    $("more").addEventListener("click", () => {
      const first = shown;
      rows(false);
      document.querySelectorAll("#rows .tag input")[first]?.focus();
    });
    $("targets").addEventListener("change", (event) => {
      target = event.target.value;
      retarget();
    });
    $("only").addEventListener("change", retarget);
    $("origin").addEventListener("change", () => {
      chosen = true;
      retarget();
    });
    $("save").addEventListener("click", save);
    $("report").addEventListener("click", () => download("label-report.txt", ask(request("save")).report, "text/plain"));

    addEventListener("pointerdown", () => (held = true), true);
    addEventListener("pointerup", release, true);
    addEventListener("pointercancel", release, true);

    const drop = $("drop");
    let inside = 0;
    addEventListener("dragenter", (event) => {
      event.preventDefault();
      inside += 1;
      drop.classList.add("over");
    });
    addEventListener("dragover", (event) => event.preventDefault());
    addEventListener("dragleave", () => {
      inside -= 1;
      if (inside <= 0) drop.classList.remove("over");
    });
    addEventListener("drop", (event) => {
      event.preventDefault();
      inside = 0;
      drop.classList.remove("over");
      if (event.dataTransfer.files.length) openFiles([...event.dataTransfer.files]);
    });
    addEventListener("beforeunload", (event) => {
      if (unsaved) event.preventDefault();
    });
    $("ferry").classList.add("ready");
  };

  start().catch((why) => say(make("p", {}, `The tool couldn’t start in this browser. Update the browser and try again. (${why})`)));
})();
