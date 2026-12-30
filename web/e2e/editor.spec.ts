import { expect, test, waitForHydration } from "./fixtures";

test.use({ strictNetwork: true });

test("rotate the sample image and download the result", async ({ page }) => {
  await page.goto("/");
  await waitForHydration(page);
  await page.getByRole("button", { name: "Try sample image" }).click();
  await expect(page.getByText("Preview up to date")).toBeVisible();

  await page.getByRole("button", { name: "Add step" }).click();
  await page.getByRole("button", { name: "Rotate" }).click();
  await expect(page.getByText(/1000 × 1600 px/)).toBeVisible();
  await expect(page.getByText("Preview up to date")).toBeVisible();

  const download = page.waitForEvent("download");
  await page.getByRole("link", { name: "Download" }).click();
  expect((await download).suggestedFilename()).toMatch(/\.png$/);
});
