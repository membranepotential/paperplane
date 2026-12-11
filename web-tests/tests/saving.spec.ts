import { readFile } from "node:fs/promises";
import { expect, test, type Page, type TestInfo } from "@playwright/test";
import { open, openDart, press, saveScreenshot, settle, state, type AppState } from "./app";

/**
 * Saving in the browser (`crates/paper-app/src/storage/browser.rs`, docs/interface/saving.md):
 * the suite every store passes, run in the page on `localStorage`; a plane saved and the plane in
 * work back after a reload; the shelf after a reload; a plane file downloaded and picked again; a
 * file that is no plane; and a full store. Each test has a fresh browser context, so a fresh
 * storage; a reload keeps it.
 */

/** The functions the program exports for these tests; trunk puts them on `window.wasmBindings`. */
type Bindings = {
  paperplaneStoreSuite(): string;
  paperplaneStoreTryWrite(bytes: number): string;
};

/** What the test interface says about saving (`crates/paper-app/src/web.rs`). */
type Saving = AppState & { planeName: string; savedPlanes: string[]; savingNotice: string | null };

async function saving(page: Page): Promise<Saving> {
  return (await state(page)) as Saving;
}

async function bindings<T>(page: Page, call: (bindings: Bindings) => T): Promise<T> {
  return page.evaluate(
    (source) => {
      const bindings = (window as unknown as { wasmBindings: Bindings }).wasmBindings;
      return new Function("bindings", `return (${source})(bindings);`)(bindings);
    },
    call.toString(),
  );
}

/** Chooses `entry` in the menu of the top bar. */
async function menu(page: Page, entry: string, testInfo: TestInfo) {
  await press(page, "app-menu", testInfo);
  await press(page, entry, testInfo);
}

test("the browser store passes the suite every store passes", async ({ page }) => {
  const problems = await open(page);
  expect(await bindings(page, (b) => b.paperplaneStoreSuite())).toBe("ok");
  const left = await page.evaluate(() => Object.keys(localStorage).filter((key) => key.startsWith("paperplane-test-")));
  expect(left, "the suite removes its keys").toEqual([]);
  expect(problems).toEqual([]);
});

test("a full store is refused as full, and what it held stays", async ({ page }) => {
  await open(page);
  await page.evaluate(() => localStorage.setItem("paperplane/plane/00000000000000aa", "kept"));
  // Browsers grant about 5 MiB per site; 20 million characters never fit.
  expect(await bindings(page, (b) => b.paperplaneStoreTryWrite(20_000_000))).toBe("Full");
  expect(await bindings(page, (b) => b.paperplaneStoreTryWrite(1_000))).toBe("ok");
  expect(await page.evaluate(() => localStorage.getItem("paperplane/plane/00000000000000aa"))).toBe("kept");
});

test("a saved plane and the plane in work are back after a reload", async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  await menu(page, "menu-save-copy", testInfo);
  // The name dialog of D87, with the free name filled in: Enter on it.
  expect((await saving(page)).controls["copy-plane-field"], "the copy asks for its name").toBeTruthy();
  await press(page, "copy-plane-confirm", testInfo);
  let app = await saving(page);
  expect(app.savingNotice).toBe("Added “Classic dart (copy)” to My planes.");
  expect(app.planeName).toBe("Classic dart (copy)");
  await saveScreenshot(page, `${testInfo.project.name}-saving-notice`);

  // A reload ends the page without another frame: the plane in work is written as it hides.
  await open(page);
  await settle(page);
  app = await saving(page);
  expect(app.step, "the step that was open").toBe("fold");
  expect(app.planeName).toBe("Classic dart (copy)");
  expect(app.savedPlanes).toEqual(["Classic dart (copy)"]);

  // The shelf shows the saved plane with a card.
  await menu(page, "menu-gallery", testInfo);
  const card = Object.keys((await state(page)).controls).find((name) => name.startsWith("saved-"));
  expect(card, "the shelf has a card").toBeTruthy();
  await press(page, card!, testInfo);
  await press(page, "gallery-open", testInfo);
  await expect.poll(async () => (await saving(page)).planeName).toBe("Classic dart (copy)");
  expect(problems).toEqual([]);
});

test("a plane file downloads, and the file picked opens on the shelf", async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  const downloading = page.waitForEvent("download");
  await menu(page, "menu-save-file", testInfo);
  const download = await downloading;
  expect(download.suggestedFilename()).toBe("Classic dart.paperplane");
  const text = await readFile(await download.path(), "utf8");
  expect(text).toContain("format: 1");
  expect((await saving(page)).savingNotice, "the browser shows a download itself").toBeNull();

  await menu(page, "menu-gallery", testInfo);
  const picking = page.waitForEvent("filechooser");
  await press(page, "gallery-open-file", testInfo);
  await (await picking).setFiles({ name: "Long glider.paperplane", mimeType: "text/plain", buffer: Buffer.from(text) });
  await expect.poll(async () => (await saving(page)).savingNotice).toBe("Added “Classic dart” to My planes.");
  const app = await saving(page);
  expect(app.savedPlanes).toEqual(["Classic dart"]);
  expect(app.step, "the plane opened").toBe("fold");

  // A file that is no plane changes nothing and says why.
  await menu(page, "menu-gallery", testInfo);
  const again = page.waitForEvent("filechooser");
  await press(page, "gallery-open-file", testInfo);
  await (await again).setFiles({ name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("hello") });
  await expect
    .poll(async () => (await saving(page)).savingNotice)
    .toBe("“notes.txt” is not a Paperplane plane. Choose a file that ends in .paperplane.");
  expect((await saving(page)).savedPlanes).toEqual(["Classic dart"]);
  expect(problems).toEqual([]);
});

test("a full store says so in the notice strip and the plane stays as it was", async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  // Fill the page's storage to the last character it takes.
  await page.evaluate(() => {
    let chunk = "x".repeat(1 << 20);
    for (let index = 0; chunk.length > 0; index++) {
      try {
        localStorage.setItem(`filler-${index}`, chunk);
      } catch {
        chunk = chunk.slice(0, chunk.length >> 1);
      }
    }
  });
  await menu(page, "menu-save-copy", testInfo);
  await press(page, "copy-plane-confirm", testInfo);
  const app = await saving(page);
  expect(app.savingNotice).toBe(
    "Paperplane could not save: the browser's storage for this page is full. Delete planes you no longer need from My planes.",
  );
  expect(app.savedPlanes).toEqual([]);
  expect(app.planeName).toBe("Classic dart");
  expect(app.controls["saving-notice-dismiss"], "the notice can be dismissed").toBeTruthy();
  await saveScreenshot(page, `${testInfo.project.name}-saving-full`);
  await press(page, "saving-notice-dismiss", testInfo);
  expect((await saving(page)).savingNotice).toBeNull();
  expect(problems).toEqual([]);
});

test("a page in the browser offers no Quit", async ({ page }, testInfo) => {
  const problems = await open(page);
  await settle(page);
  expect((await state(page)).controls["gallery-quit"], "not on the start screen").toBeFalsy();
  await press(page, "app-menu", testInfo);
  expect((await state(page)).controls["menu-about"], "the menu is open").toBeTruthy();
  expect((await state(page)).controls["menu-quit"], "not in the menu").toBeFalsy();
  expect(problems).toEqual([]);
});
