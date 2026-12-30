import { expect, type Page } from "@playwright/test";

export { test } from "./browser-health";
export { expect };

export async function waitForHydration(page: Page, timeout = 10_000) {
  await expect(page.getByRole("button", { name: "Try sample image" })).toBeVisible({ timeout });
}
