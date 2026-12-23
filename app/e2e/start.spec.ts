import { expect, test } from '@playwright/test';

test('the start screen is in Turkish and loads nothing from elsewhere', async ({ page, baseURL }) => {
  const foreign: string[] = [];
  const errors: string[] = [];
  page.on('request', (request) => {
    if (new URL(request.url()).origin !== baseURL) foreign.push(request.url());
  });
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');

  await expect(page.getByRole('heading', { level: 1 })).toHaveText('PASTAL');
  await expect(page.getByRole('heading', { name: 'Son sipariÅŸler' })).toBeVisible();
  await expect(page.getByText('HenÃ¼z sipariÅŸ yok.')).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', 'tr');
  expect(foreign).toEqual([]);
  expect(errors).toEqual([]);
});

test('the bundled font covers the Turkish letters', async ({ page }) => {
  await page.goto('/');
  const loaded = await page.evaluate(async () => {
    const faces = await document.fonts.load("800 18px 'Sofia Sans'", 'ðýþÝÞÐçöü');
    return faces.length > 0 && faces.every((face) => face.status === 'loaded');
  });
  expect(loaded).toBe(true);
});
