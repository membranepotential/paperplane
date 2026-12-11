import { readFile } from "node:fs/promises";
import { expect, test, type Page, type TestInfo } from "@playwright/test";
import { open, press, redraw, settle } from "./app";

/**
 * The session log in the browser (`crates/paper-app/src/journal/browser.rs`, D65,
 * docs/architecture/session-log.md): a ring of the last events in `sessionStorage` that
 * survives a reload of the tab, `sessionLog()` on the test interface, the download from the
 * menu entry "Session log", which the program's own reader accepts, and the input record
 * with `?journal=full`. Each test has a fresh browser context, so a fresh tab.
 */

/** The keys of the ring's pieces in `sessionStorage` begin with this (D81). */
const PIECE = "paperplane/journal/";
/** The key under which a build before D81 kept the whole ring. */
const WHOLE = "paperplane/journal";
/** The most bytes of a piece (`PIECE_BYTES`), unless one line is longer. */
const PIECE_BYTES = 16 * 1024;

/** The ring as the tab keeps it: its pieces in order, joined. */
async function storedRing(page: Page): Promise<string> {
  return page.evaluate((prefix) => {
    const pieces = Object.keys(sessionStorage)
      .filter((key) => key.startsWith(prefix))
      .map((key) => [Number(key.slice(prefix.length)), sessionStorage.getItem(key) ?? ""] as const)
      .sort(([a], [b]) => a - b);
    return pieces.map(([, text]) => text).join("");
  }, PIECE);
}

/** What `paperplaneReadSessionLog` says of a session log: what the reader found in it. */
type Read =
  | { kinds: string[]; feeds: number; files: number; cut: number; damaged: number; dropped: number; loads: number }
  | { error: string };

async function sessionLog(page: Page): Promise<string | null> {
  return page.evaluate(() => (window as unknown as { paperplane: { sessionLog(): string | null } }).paperplane.sessionLog());
}

/** Reads `text` with the program's reader, the one `paperplane --journal-summary` uses. */
async function read(page: Page, text: string): Promise<Read> {
  const answer = await page.evaluate((text) => {
    const bindings = (window as unknown as { wasmBindings: { paperplaneReadSessionLog(text: string): string } }).wasmBindings;
    return bindings.paperplaneReadSessionLog(text);
  }, text);
  return JSON.parse(answer) as Read;
}

function kinds(log: Read): string[] {
  if ("error" in log) throw new Error(`the reader refuses the log: ${log.error}`);
  return log.kinds;
}

/** Chooses the Classic dart in the gallery and opens it in the Fold step. */
async function foldTheDart(page: Page, testInfo: TestInfo) {
  await press(page, "plane-classic_dart", testInfo);
  await press(page, "gallery-fold", testInfo);
  await expect.poll(async () => (await page.evaluate(() => (window as unknown as { paperplane: { step: string } }).paperplane.step))).toBe("fold");
  await settle(page);
}

test("the ring fills, survives a reload, and the download is a log the reader accepts", async ({ page }, testInfo) => {
  const problems = await open(page);
  await foldTheDart(page, testInfo);

  const before = await read(page, (await sessionLog(page))!);
  expect(kinds(before)[0], "the log begins with the session").toBe("session");
  expect(kinds(before)).toContain("graphics");
  expect(kinds(before)).toContain("screen");
  expect("feeds" in before && before.feeds, "no input record without ?journal=full").toBe(0);

  // A reload ends the page without another frame: the ring is written as the page hides.
  await open(page);
  expect(await storedRing(page), "the ring is in the tab").not.toBe("");
  const after = kinds(await read(page, (await sessionLog(page))!));
  expect(after.filter((kind) => kind === "session"), "both page loads, in one log").toHaveLength(2);
  const opened = after.indexOf("opened", after.indexOf("session") + 1);
  expect(opened, "the dart's opening from before the reload is kept").toBeGreaterThan(0);

  // The menu entry says where the log is and hands it over as a download.
  await press(page, "app-menu", testInfo);
  await press(page, "menu-session-log", testInfo);
  // Egui places a new dialog in the frame after it measured it; under load
  // the test once read the button's place from the frame before and missed it.
  await redraw(page);
  const downloading = page.waitForEvent("download");
  await press(page, "session-log-hand-over", testInfo);
  const download = await downloading;
  expect(download.suggestedFilename()).toMatch(/^paperplane-session-.*\.jsonl$/);
  const text = await readFile(await download.path(), "utf8");
  const downloaded = await read(page, text);
  expect(kinds(downloaded).slice(0, after.length), "the download holds the ring").toEqual(after);
  expect("cut" in downloaded && downloaded.cut, "no cut line").toBe(0);
  // The reader tells the page loads apart, and says that nothing was dropped or damaged.
  expect("loads" in downloaded && downloaded.loads, "two page loads").toBe(2);
  expect("dropped" in downloaded && downloaded.dropped, "nothing dropped").toBe(0);
  expect("damaged" in downloaded && downloaded.damaged, "nothing damaged").toBe(0);
  await testInfo.attach("session-log.jsonl", { body: text, contentType: "text/plain" });
  expect(problems).toEqual([]);
});

test("with ?journal=full the log records the input too", async ({ page }, testInfo) => {
  const problems = await open(page, "?journal=full");
  await foldTheDart(page, testInfo);
  const log = await read(page, (await sessionLog(page))!);
  expect(kinds(log)[0]).toBe("session");
  expect("feeds" in log && log.feeds, "the opening and the frames are recorded").toBeGreaterThan(2);
  expect(problems).toEqual([]);
});

test("an urgent event is in the tab at once, and its write costs a piece of the ring, not the ring", async ({ page }, testInfo) => {
  // A tab whose ring is full, as a build before D81 kept it: about 1 MiB in one key.
  await page.addInitScript((whole) => {
    if (sessionStorage.getItem("prefilled")) return;
    sessionStorage.setItem("prefilled", "yes");
    const line = JSON.stringify({ t: 1.5, frame: 100, clock: "12:00:00", kind: "key", key: "A".repeat(120) });
    sessionStorage.setItem(whole, `${line}\n`.repeat(Math.floor((1024 * 1024 - 8192) / (line.length + 1))));
  }, WHOLE);
  const problems = await open(page);
  expect(await page.evaluate((key) => sessionStorage.getItem(key), WHOLE), "read once, then kept in pieces").toBeNull();
  expect((await storedRing(page)).length, "the full ring, in pieces").toBeGreaterThan(1024 * 1024 - PIECE_BYTES - 8192);
  await foldTheDart(page, testInfo);

  // Every write to `sessionStorage` from here on, by its size. The saved
  // planes go to `localStorage`.
  await page.evaluate(() => {
    const written: number[] = [];
    (window as unknown as { written: number[] }).written = written;
    const setItem = Storage.prototype.setItem;
    Storage.prototype.setItem = function (this: Storage, key: string, value: string) {
      if (this === sessionStorage) written.push(value.length);
      setItem.call(this, key, value);
    };
  });
  // "Save as a copy" is a `shelf` event, which is urgent (D65).
  await press(page, "app-menu", testInfo);
  await press(page, "menu-save-copy", testInfo);
  await press(page, "copy-plane-confirm", testInfo);
  // Read at once, without a reload or the page hiding, which copy the ring too.
  const ring = await storedRing(page);
  expect(ring.split("\n").some((line) => line.includes('"kind":"shelf"')), "the shelf event is in the tab").toBe(true);
  const written = await page.evaluate(() => (window as unknown as { written: number[] }).written);
  expect(written.length, "the ring was written").toBeGreaterThan(0);
  expect(Math.max(...written), "no write holds more than a piece").toBeLessThanOrEqual(PIECE_BYTES);

  // A reload reads the pieces back: the earlier lines, the save, and the new page load.
  await open(page);
  const after = kinds(await read(page, (await sessionLog(page))!));
  expect(after.filter((kind) => kind === "session"), "both page loads").toHaveLength(2);
  expect(after).toContain("shelf");
  expect(after.filter((kind) => kind === "key").length, "the lines from before").toBeGreaterThan(5000);
  expect(problems).toEqual([]);
});
