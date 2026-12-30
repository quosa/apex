import { expect, test } from "@playwright/test";
import cases from "../../fixtures/fingerprint.json" with { type: "json" };

test("the browser build gives the same results as the native build", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator('tr[data-ok="true"]')).toHaveCount(cases.length);
  await expect(page.locator('tr[data-ok="false"]')).toHaveCount(0);
});
