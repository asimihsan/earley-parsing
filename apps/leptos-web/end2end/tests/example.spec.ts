/**
 * Copyright 2025 Asim Ihsan
 *
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
 * If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * SPDX-License-Identifier: MPL-2.0
 */

import { test, expect } from "@playwright/test";

const appUrl = process.env.EARLEY_TEST_URL ?? "http://localhost:8080/";

test("homepage has title 'Earley Parser Demo'", async ({ page }) => {
  await page.goto(appUrl);

  await expect(page).toHaveTitle("Earley Parser Demo");
});

test("compiled WASM accepts and rejects arithmetic inputs", async ({ page }) => {
  const pageErrors: string[] = [];
  page.on("pageerror", (error) => pageErrors.push(error.message));

  const wasm = page.waitForResponse((response) => response.url().endsWith(".wasm"));
  const response = await page.goto(appUrl);
  expect(response?.status()).toBe(200);
  expect((await wasm).status()).toBe(200);

  const source = page.locator("textarea");
  const parse = page.getByRole("button", { name: "Parse", exact: true });
  await expect(source).toHaveValue("id + id * id");
  await parse.click();
  await expect(page.locator(".status-accepted")).toBeVisible();

  await source.fill("id + * id");
  await parse.click();
  await expect(page.locator(".status-rejected")).toBeVisible();
  expect(pageErrors).toEqual([]);
});
