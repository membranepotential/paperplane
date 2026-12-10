import { expect, test, type Page } from "@playwright/test";
import { open } from "./app";

/**
 * The store of saved planes in the browser (`crates/paper-app/src/storage/browser.rs`):
 * the suite every store passes, run in the page on `localStorage`, and a store
 * that is full. Each test has a fresh browser context, so a fresh storage.
 */

/** The functions the program exports for these tests; trunk puts them on `window.wasmBindings`. */
type Bindings = {
  paperplaneStoreSuite(): string;
  paperplaneStoreTryWrite(bytes: number): string;
};

async function bindings<T>(page: Page, call: (bindings: Bindings) => T): Promise<T> {
  return page.evaluate(
    (source) => {
      const bindings = (window as unknown as { wasmBindings: Bindings }).wasmBindings;
      return new Function("bindings", `return (${source})(bindings);`)(bindings);
    },
    call.toString(),
  );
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
