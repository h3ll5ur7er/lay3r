import { expect, test } from '@playwright/test';

test.describe('Workshop (UC-06) on the simulated fleet', () => {
  test('shows every printer with its state', async ({ page }) => {
    await page.goto('/workshop?frozen');
    await expect(page.locator('l3-printer-card')).toHaveCount(4);
    await expect(page.locator('[data-printer=x1c] .pill')).toHaveText(/Printing/);
    await expect(page.locator('[data-printer=a1] .pill')).toHaveText(/Clear the bed/);
    await expect(page.locator('[data-printer=ender] .pill')).toHaveText(/Ready/);
    await expect(page.getByRole('heading', { level: 1 })).toContainText('Two printing.');
  });

  test('bed clear starts the next queued job (CC-11, ADR-007)', async ({ page }) => {
    await page.goto('/workshop?frozen');
    const a1 = page.locator('[data-printer=a1]');
    await a1.getByRole('button', { name: /Bed is clear — start next/ }).click();
    await expect(a1.locator('.pill')).toHaveText(/Printing/);
    await expect(a1).toContainText('Cable clip ×6');
    await expect(page.locator('.queue')).not.toContainText('Cable clip ×6');
    await expect(page.getByRole('heading', { level: 1 })).toContainText('Three printing.');
  });

  test('pause and resume a running print', async ({ page }) => {
    await page.goto('/workshop?frozen');
    const x1c = page.locator('[data-printer=x1c]');
    await x1c.getByRole('button', { name: 'Pause' }).click();
    await expect(x1c.locator('.pill')).toHaveText(/Paused/);
    await x1c.getByRole('button', { name: 'Resume' }).click();
    await expect(x1c.locator('.pill')).toHaveText(/Printing/);
  });

  test('progress moves while you watch (live simulation)', async ({ page }) => {
    await page.goto('/workshop');
    const pct = page.locator('[data-printer=x1c] .pct');
    const read = async () => Number((await pct.textContent())?.replace('%', ''));
    const first = await read();
    await expect.poll(read, { timeout: 15_000 }).toBeGreaterThan(first);
  });
});
